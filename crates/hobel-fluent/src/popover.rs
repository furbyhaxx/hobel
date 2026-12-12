//! Fluent anchored surfaces using Hobel Kit placement and dismissal.

use std::rc::Rc;

use hobel::{El, Tx, col, row, text};
use hobel_kit::{Kit, Placement, headless, popover};

use crate::{Button, ButtonAppearance, FluentScope, FluentTheme, FluentTransition};

/// An anchored surface for supplemental content and related actions.
pub struct Popover {
    key: String,
    name: String,
    trigger: El,
    content: Option<El>,
    open: bool,
    placement: Placement,
    width: f32,
    modal: bool,
}

impl Popover {
    pub fn new(key: impl Into<String>, name: impl Into<String>, trigger: El) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            trigger,
            content: None,
            open: false,
            placement: Placement::BottomStart,
            width: 280.0,
            modal: false,
        }
    }

    pub fn content(mut self, content: El) -> Self {
        self.content = Some(content);
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(1.0);
        self
    }

    /// Returns the trigger and appends the open surface to the window's overlay layer.
    pub fn build<S: 'static>(
        self,
        theme: &FluentTheme,
        kit: &Kit,
        layer: &mut Vec<El>,
        dismiss: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let immediate = theme.immediate_presence();
        headless::Popover::new(self.key)
            .label(self.name)
            .trigger(self.trigger)
            .open(self.open)
            .placement(self.placement)
            .modal(self.modal)
            .on_close_tx(move |state, tx| {
                if immediate {
                    tx.instant();
                }
                dismiss(state, tx);
            })
            .content_with(|| surface(col().children(self.content), self.width, theme, kit))
            .build(layer)
    }

    /// Use the invoking subtree's palette and elevation when mounting the popup.
    pub fn build_scoped<S: 'static>(
        self,
        scope: &FluentScope,
        layer: &mut Vec<El>,
        dismiss: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        self.build(scope.theme(), &scope.kit(), layer, dismiss)
    }
}

/// A light-dismiss Flyout that takes focus while open.
pub struct Flyout;

impl Flyout {
    /// Builds an anchored flyout configuration. Mount nested overlays after their parent.
    pub fn anchored(key: impl Into<String>, name: impl Into<String>, trigger: El) -> Popover {
        let mut popover = Popover::new(key, name, trigger);
        popover.modal = true;
        popover
    }
}

/// Contextual onboarding attached to an independently usable target.
pub struct TeachingTip {
    key: String,
    anchor: String,
    title: String,
    message: String,
    dismiss_label: String,
    action: Option<El>,
    placement: Placement,
    light_dismiss: bool,
}

impl TeachingTip {
    pub fn new(
        key: impl Into<String>,
        anchor: impl Into<String>,
        title: impl Into<String>,
        message: impl Into<String>,
        dismiss_label: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            anchor: anchor.into(),
            title: title.into(),
            message: message.into(),
            dismiss_label: dismiss_label.into(),
            action: None,
            placement: Placement::BottomStart,
            light_dismiss: false,
        }
    }

    pub fn action(mut self, action: El) -> Self {
        self.action = Some(action);
        self
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// Also dismiss on a press outside the tip.
    pub fn light_dismiss(mut self, enabled: bool) -> Self {
        self.light_dismiss = enabled;
        self
    }

    /// Mount while the tip is open. The target retains its original role and action.
    pub fn mount<S: 'static>(
        self,
        theme: &FluentTheme,
        kit: &Kit,
        layer: &mut Vec<El>,
        on_dismiss: impl Fn(&mut S, &mut Tx) + 'static,
    ) {
        let dismiss = Rc::new(on_dismiss);
        let button_dismiss = Rc::clone(&dismiss);
        let close = Button::new(format!("{}-dismiss", self.key), self.dismiss_label)
            .appearance(ButtonAppearance::Secondary)
            .build(theme, move |state, tx| button_dismiss(state, tx));
        let actions = row()
            .w_full()
            .gap(8.0)
            .items_center()
            .flex_wrap()
            .children(self.action)
            .child(close);

        let body = col()
            .min_w(0.0)
            .gap(10.0)
            .child(
                text(&self.title)
                    .font(FluentTheme::SUBTITLE)
                    .color(theme.text())
                    .wrap(),
            )
            .child(
                text(self.message)
                    .font(FluentTheme::BODY)
                    .color(theme.secondary_text())
                    .wrap(),
            )
            .child(actions);
        let popup = headless::Popover::new(self.key)
            .open(true)
            .modal(false)
            .label(self.title)
            .placement(self.placement)
            .content(surface(body, 300.0, theme, kit));
        let close = move |state: &mut S, tx: &mut Tx| dismiss(state, tx);
        let popup = if self.light_dismiss {
            popup.on_close_tx(close)
        } else {
            popup.dismiss(headless::Dismiss::escape_only_tx(close))
        };
        popup.mount_at(&self.anchor, layer);
    }
}

pub(crate) fn surface(body: El, width: f32, theme: &FluentTheme, kit: &Kit) -> El {
    let chrome = col()
        .w(width)
        .min_w(0.0)
        .min_h(0.0)
        .child(popover::fit_scroll(body.w_full().padding(theme.surface_padding())));
    popover::raised(kit, chrome, 8.0)
        .fill(theme.surface())
        .border(1.0, theme.stroke)
        .transition(theme.transition(FluentTransition::Overlay))
        .token_motion(kit.motion.overlay)
}
