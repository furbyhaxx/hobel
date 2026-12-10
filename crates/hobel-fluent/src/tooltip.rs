//! Fluent tooltips over Hobel's timed, keyboard-aware help surfaces.

use hobel::{El, HelpLook, Side};

use crate::FluentTheme;

/// A short description attached to a control. Set the window appearance with
/// [`FluentTheme::for_window`] so hover and keyboard focus share the Fluent tooltip.
pub struct Tooltip {
    text: String,
    side: Option<Side>,
    delay: Option<f64>,
}

impl Tooltip {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            side: None,
            delay: None,
        }
    }

    /// Preferred placement. The tooltip flips when that side is too close to the window edge.
    pub fn side(mut self, side: Side) -> Self {
        self.side = Some(side);
        self
    }

    /// Overrides this target's pointer delay, in seconds. Keyboard focus shows immediately.
    pub fn delay(mut self, seconds: f64) -> Self {
        self.delay = Some(seconds);
        self
    }

    pub fn build(self, target: El) -> El {
        let mut target = target.help(self.text);
        if let Some(side) = self.side {
            target = target.help_side(side);
        }
        if let Some(delay) = self.delay {
            target = target.help_delay(delay);
        }
        target
    }
}

pub(crate) fn look(theme: FluentTheme) -> HelpLook {
    let look = HelpLook::system(false)
        .fill(theme.surface())
        .ink(theme.text())
        .ring(1.0, theme.stroke)
        .radius(4.0)
        .padding(8.0, 5.0)
        .font(FluentTheme::CAPTION)
        .max_width(Some(320.0))
        .gap(4.0)
        .margin(8.0)
        .delay(0.4)
        .on_focus(true);
    if theme.forced_colors() {
        look
    } else {
        look.fade(0.1, 0.08, 1.0)
    }
}
