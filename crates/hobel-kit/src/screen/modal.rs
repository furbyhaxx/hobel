use hobel::{col, row, Cx, Edge, El, Transition, Tx};

use super::Adaptive;
use crate::{Button, Dialog, Kit};

/// A form or question over the app: a centred dialog where there is room, a sheet at the bottom on
/// phones. It pads its content, stacks its fields, keeps its buttons above the keyboard, traps
/// focus and closes on Escape, a press outside or the system's back gesture. With a mouse it opens
/// in its first text field, and Return presses its primary button.
///
/// ```
/// # use hobel::Cx;
/// # use hobel_kit::{Kit, Modal};
/// # struct App { adding: bool, title: String }
/// # impl App { fn save(&mut self) {} }
/// # fn overlays(s: &App, k: &Kit, cx: &mut Cx<App>) {
/// Modal::new("new-habit", "New habit")
///     .open(s.adding)
///     .on_close(|s: &mut App| s.adding = false)
///     .primary("Add habit", !s.title.is_empty(), |s: &mut App| s.save())
///     .mount(k, cx);
/// # }
/// ```
pub struct Modal {
    dialog: Dialog,
    open: bool,
    children: Vec<El>,
    primary: Option<Button>,
    primary_on_return: bool,
    secondary: Option<Button>,
    width: f32,
}

impl Modal {
    /// Creates a closed modal. `key` must be unique among the window's modals.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            dialog: Dialog::new(key, title).fit(),
            open: false,
            children: Vec::new(),
            primary: None,
            primary_on_return: true,
            secondary: None,
            width: 460.0,
        }
    }

    /// Shows the modal. Keep mounting it while closed.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Explains the question or form under the title.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.dialog = self.dialog.description(text);
        self
    }

    /// Appends a field or other content.
    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    /// The dialog's width in points where it isn't a sheet. The default is 460.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Closes the modal without doing anything.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S) + Clone + 'static) -> Self {
        self.dialog = self.dialog.on_close(f);
        self
    }

    /// The action the modal is for, which Return presses too. While `enabled` is false the button
    /// shows but does nothing.
    pub fn primary<S: 'static>(self, label: impl Into<String>, enabled: bool, f: impl Fn(&mut S) + 'static) -> Self {
        self.primary_tx(label, enabled, move |s, _| f(s))
    }

    /// Like [`Self::primary`], with access to the transaction.
    pub fn primary_tx<S: 'static>(
        mut self,
        label: impl Into<String>,
        enabled: bool,
        f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.primary = Some(Button::new(label).primary().disabled(!enabled).on_press_tx(f));
        self
    }

    /// The action of a question whose answer can't be taken back, such as "Delete plan". It is red,
    /// and Return leaves it alone.
    pub fn destructive<S: 'static>(self, label: impl Into<String>, f: impl Fn(&mut S) + 'static) -> Self {
        self.destructive_tx(label, move |s, _| f(s))
    }

    /// Like [`Self::destructive`], with access to the transaction.
    pub fn destructive_tx<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.primary = Some(Button::new(label).destructive().on_press_tx(f));
        self.primary_on_return = false;
        self
    }

    /// A second choice beside the primary: "Cancel", "Delete".
    pub fn secondary(mut self, button: Button) -> Self {
        self.secondary = Some(button);
        self
    }

    /// Mounts the modal over the window.
    pub fn mount<S: 'static>(self, k: &Kit, cx: &mut Cx<S>) {
        let a = Adaptive::full(cx);
        let mut layer = Vec::new();
        self.build(k, &a, &mut layer);
        cx.extend_overlays(layer);
    }

    /// Builds the modal's layers for the room in `a`.
    pub fn build(self, k: &Kit, a: &Adaptive, layer: &mut Vec<El>) {
        if !self.open {
            return;
        }
        let sheet = a.is_compact();
        let pad = k.dialog_metrics().padding.max(16.0);
        let mut dialog = self.dialog.open(true).focus_field(!a.touch).fit_height(a.height).width(if sheet { 560.0 } else { self.width });
        dialog = if sheet {
            dialog.bottom_aligned().presence(Some(Transition::move_edge(Edge::Bottom)))
        } else {
            dialog.presence(Some(Transition::scale(0.97)))
        };
        if !self.children.is_empty() {
            dialog = dialog.child(col().w_full().gap(16.0).px(pad).pb(pad).children(self.children));
        }
        let primary = self.primary.map(|b| b.build(k));
        let primary = if self.primary_on_return { primary.map(El::default_button) } else { primary };
        let buttons = self.secondary.map(|b| b.build(k)).into_iter().chain(primary);
        let buttons: Vec<El> = if sheet {
            buttons.map(|b| b.grow(1.0).min_w(0.0)).collect()
        } else {
            buttons.collect()
        };
        if !buttons.is_empty() {
            dialog = dialog.footer(row().w_full().justify_end().gap(8.0).px(pad).pb(pad).children(buttons));
        }
        dialog.build(k, layer);
    }
}
