//! A Fluent switch with shared input and accessibility behavior.

use hobel::{Color, El, Tx, el, row};
use hobel_kit::headless;

use crate::FluentTheme;

/// A two-state setting. The application owns the value.
pub struct Switch {
    key: String,
    label: String,
    on: bool,
    disabled: bool,
}

impl Switch {
    pub fn new(key: impl Into<String>, label: impl Into<String>, on: bool) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            on,
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn build<S: 'static>(
        self,
        theme: &FluentTheme,
        change: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> El {
        let (track, thumb, stroke) = if self.disabled {
            (
                theme.disabled_fill,
                theme.disabled_text,
                theme.disabled_text,
            )
        } else if self.on {
            (theme.accent, theme.on_accent, Color::TRANSPARENT)
        } else {
            (
                theme.surface(),
                theme.secondary_text(),
                theme.secondary_text(),
            )
        };
        let gap = el().key("gap").grow(1.0);
        let dot = el().key("thumb").size(12.0, 12.0).radius(6.0).fill(thumb);
        let parts = if self.on { [gap, dot] } else { [dot, gap] };
        let visual = row()
            .size(40.0, 20.0)
            .center_y()
            .px(4.0)
            .radius(10.0)
            .fill(track)
            .outline(1.0, -1.0, stroke)
            .children(parts)
            .a11y_hidden();
        let root = row()
            .key(self.key)
            .size(48.0, 34.0)
            .center()
            .radius(7.0)
            .focus_ring(2.0, 0.0, theme.focus)
            .child(visual);
        let root = if self.disabled {
            root
        } else {
            root.cursor(hobel::Cursor::Pointer)
        };
        let next = !self.on;
        headless::Switch::new(self.on, root)
            .label(self.label)
            .disabled(self.disabled)
            .on_toggle_tx(move |state, tx| change(state, next, tx))
            .build()
    }
}
