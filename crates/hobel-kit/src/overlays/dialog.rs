//! Modal surface; focus, dismissal and background inertness belong to Hobel. Whether it's open is
//! the app's; its focus lifecycle is Hobel's modal stack (`runtime/input/modal_focus.rs`), as
//! Desktop's dialog stack has it (`ui/src/context/dialog-machine.ts`): the top dialog holds the
//! trap, opens on its content and hands focus back to where it was before it opened.
use super::overlay::scrim_key;
use crate::controls::text_input::CARET_MARGIN;
use crate::{ControlSize, IconButton, IconButtonVariant, Kit};
use hobel::{col, el, row, text, El, ScrollSpec, TextStyle, Transition};

pub struct Dialog {
    transition: Option<Transition>,
    key: String,
    title: String,
    description: Option<String>,
    body: Vec<El>,
    open: bool,
    outside: bool,
    width: f32,
    fit: bool,
    bottom_aligned: bool,
    footer: Option<El>,
    close_label: Option<String>,
    close_disabled: bool,
    close: Option<Box<dyn FnOnce(El) -> El>>,
    button: Option<Box<dyn FnOnce(El) -> El>>,
    close_button: bool,
    focus_field: bool,
    whole: bool,
}
impl Dialog {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            transition: None,
            key: key.into(),
            title: title.into(),
            description: None,
            body: Vec::new(),
            open: false,
            outside: true,
            width: 480.0,
            fit: false,
            bottom_aligned: false,
            footer: None,
            close_label: None,
            close_disabled: false,
            close: None,
            button: None,
            close_button: true,
            focus_field: false,
            whole: false,
        }
    }
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
    /// Set the dialog's presence transition while retaining its modal focus behavior.
    pub fn presence(mut self, transition: Option<Transition>) -> Self {
        self.transition = transition;
        self
    }
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
    pub fn child(mut self, body: El) -> Self {
        self.body.push(body);
        self
    }
    /// Places actions below the scrollable body so they remain visible in a short dialog.
    pub fn footer(mut self, footer: El) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Aligns the dialog to the bottom of the visible area instead of centering it.
    /// Use with [`Self::fit`] for a sheet that sizes itself to its content.
    pub fn bottom_aligned(mut self) -> Self {
        self.bottom_aligned = true;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    /// Sizes the panel to its header and body instead of the standard 368 point height, for
    /// short dialogs such as a confirmation. The panel is capped at the visible window's height
    /// less its 16 point margin; long body content scrolls without moving the header or footer.
    pub fn fit(mut self) -> Self {
        self.fit = true;
        self
    }
    pub fn click_outside(mut self, close: bool) -> Self {
        self.outside = close;
        self
    }
    /// The accessible name for the header's close button (the web's `aria-label`), `"Close"` by
    /// default. Accessibility-only (not drawn); blank values fall back to `"Close"`.
    ///
    /// ```
    /// # use hobel_kit::{Dialog, Kit};
    /// # struct App { open: bool }
    /// # let s = App { open: true };
    /// # let kit = Kit::neutral(true);
    /// # let mut layer = Vec::new();
    /// Dialog::new("confirm", "Confirmer")
    ///     .open(s.open)
    ///     .close_label("Fermer")
    ///     .on_close(|s: &mut App| s.open = false)
    ///     .build(&kit, &mut layer);
    /// ```
    pub fn close_label(mut self, label: impl Into<String>) -> Self {
        self.close_label = Some(label.into());
        self
    }
    /// Disables dismissal while an action is in flight (such as saving): when `true` and
    /// [`Self::on_close`] is set, the header's close button stays visible in its disabled state
    /// and Escape and outside clicks are ignored. Without [`Self::on_close`], the close button
    /// stays omitted and dismissal remains disabled.
    ///
    /// ```
    /// # use hobel_kit::{Dialog, Kit};
    /// # struct App { open: bool, saving: bool }
    /// # let s = App { open: true, saving: true };
    /// # let kit = Kit::neutral(true);
    /// # let mut layer = Vec::new();
    /// Dialog::new("save", "Saving changes")
    ///     .open(s.open)
    ///     .close_disabled(s.saving)
    ///     .on_close(|s: &mut App| s.open = false)
    ///     .build(&kit, &mut layer);
    /// ```
    pub fn close_disabled(mut self, disabled: bool) -> Self {
        self.close_disabled = disabled;
        self
    }
    /// Opens with focus in the first text field instead of on the close button, so typing in a
    /// form starts at once ([`El::modal_focus_field`]). Leave it off where fingers drive the
    /// window: a focused field raises the keyboard.
    pub fn focus_field(mut self, on: bool) -> Self {
        self.focus_field = on;
        self
    }
    /// Scrolls the header and footer along with the body where the `height` left beside the safe
    /// areas and the keyboard has no room for all three: a phone on its side.
    pub(crate) fn fit_height(mut self, height: f32) -> Self {
        self.whole = height < 360.0;
        self
    }
    /// Shows the header's close button (the default). `false` leaves it out while Escape and
    /// outside clicks still request dismissal through [`Self::on_close`]: for a dialog whose own
    /// Cancel already says no, so there aren't two ways to.
    pub fn close_button(mut self, shown: bool) -> Self {
        self.close_button = shown;
        self
    }
    /// Requests to dismiss the dialog: the header's close button, Escape, and outside clicks
    /// (when [`Self::click_outside`] is true). Without it the dialog still opens as a modal,
    /// leaves out the close button, and closes only from its own controls.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S) + Clone + 'static) -> Self {
        let button = f.clone();
        self.button = Some(Box::new(move |e| e.on_press(button)));
        // The policy is applied at build time, regardless of builder call order.
        self.close = Some(Box::new(move |e| e.modal(true, f)));
        self
    }
    /// Mounts a full-window scrim and lays out the panel inside the safe area, above the keyboard.
    pub fn build(self, k: &Kit, layer: &mut Vec<El>) {
        if !self.open {
            return;
        }
        let dm = k.dialog_metrics();
        let title_font = dm.title.unwrap_or_else(|| {
            if self.description.is_some() {
                TextStyle { size: 15.0, tracking: -0.13, ..k.ty.ui_medium }.lh(20.0)
            } else {
                crate::leading(k.ty.ui_medium, 16.0, 13.0)
            }
        });
        // The title wraps, as the description does: a long one (a translation, a file's name) takes
        // a second line instead of running under the close button beside it.
        let mut title = col()
            .grow(1.0)
            .shrink()
            .gap(4.0)
            .child(text(self.title.clone()).font(title_font).color(k.c.text_base).wrap().w_full());
        if let Some(description) = self.description.clone() {
            title = title.child(text(description).font(crate::leading(k.ty.ui, 20.0, 13.0)).color(k.c.text_muted).wrap().w_full());
        }
        let close_size = k.metrics.icon_button.map_or(20.0, |ib| ib.get(ControlSize::Regular).size.max(20.0));
        let mut header = row().key("header").w_full().padding(dm.padding).child(title);
        header = if close_size > 20.0 && self.description.is_none() { header.center_y() } else { header.items_start() };
        if let Some(button) = self.button.filter(|_| self.close_button) {
            let close_label = self
                .close_label
                .filter(|l| !l.trim().is_empty())
                .unwrap_or_else(|| hobel::labels::label(hobel::Label::Close));
            let dismiss = IconButton::new(k.glyph.close)
                .variant(IconButtonVariant::Ghost)
                .control_size(ControlSize::Regular)
                .label(close_label)
                .disabled(self.close_disabled)
                .build(k)
                .key("close");
            let dismiss = if self.close_disabled { dismiss } else { button(dismiss) };
            let dismiss = if close_size > 20.0 {
                dismiss.size(close_size, close_size)
            } else {
                dismiss.size(20.0, 20.0).mt(-2.0).mr(-2.0)
            };
            header = header.child(dismiss);
        }
        let scroll = ScrollSpec { stick_bottom: false };
        let body = col().key("body").w_full().children(self.body);
        let body = if self.whole { body } else { body.shrink().min_h(0.0).scroll(scroll).scroll_margin(CARET_MARGIN) };
        let (panel, body) = if self.fit { (col(), body) } else { (col().h(368.0), body.grow(1.0)) };
        let panel = panel.description(self.description.unwrap_or_default());
        let panel = k.elevate(
            panel
                .key(format!("{}-dialog", self.key))
                .role("dialog")
                .label(self.title.clone())
                .w_full()
                .max_w(self.width)
                .shrink()
                .min_h(0.0)
                .radius(dm.radius)
                .fill(k.c.layer_01)
                .child(header)
                .child(body)
                .children(self.footer)
                .token_motion(k.motion.overlay),
            &k.elevation.overlay,
        );
        let panel = if self.whole { panel.scroll(scroll).scroll_margin(CARET_MARGIN) } else { panel };
        let panel = match self.transition {
            Some(transition) => panel.transition(transition),
            None => panel,
        };
        let panel = match (self.close, self.close_disabled) {
            (Some(close), false) => close(panel).modal_click_outside(self.outside),
            _ => panel.modal_trap(),
        }
        .modal_focus_field(self.focus_field);
        layer.push(
            el().key(scrim_key(&self.key))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .fill(k.c.scrim)
                .token_motion(k.motion.overlay)
                .a11y_hidden(),
        );
        let frame = col()
            .key(format!("{}-layer", self.key))
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .window_inset_padding([if self.whole { 8.0 } else { 16.0 }; 4])
            .items_center();
        let frame = if self.bottom_aligned { frame.justify_end() } else { frame.center() };
        layer.push(frame.child(panel));
    }

    /// Mounts the dialog directly into `cx`'s view-scoped overlay layer
    /// ([`Cx::push_overlay`](hobel::Cx::push_overlay)) without requiring a `&mut Vec<El>`.
    pub fn mount<S: 'static>(self, k: &Kit, cx: &mut hobel::Cx<S>) {
        let mut layer = Vec::new();
        self.fit_height(crate::Adaptive::full(cx).height).build(k, &mut layer);
        cx.extend_overlays(layer);
    }
}

#[cfg(test)]
#[path = "dialog_tests.rs"]
mod tests;
