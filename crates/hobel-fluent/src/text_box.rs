//! Fluent's focus treatment applies to pointer, keyboard and IME editing.
use crate::FluentTheme;
use hobel::{Align, El, el, icon};

pub struct TextBox;

impl TextBox {
    /// Single-line filter with a decorative trailing search glyph, as used in Settings lists.
    pub fn search(input: El, theme: &FluentTheme) -> El {
        el().w_full()
            .min_w(0.0)
            .h(32.0)
            .child(
                Self::style(
                    input.single_line().align_y(Align::Center).w_full().h_full(),
                    theme,
                )
                .pr(32.0),
            )
            .child(
                icon(&hobel_icons::SEARCH, 14.0)
                    .pin(None, Some(9.0), Some(9.0), None)
                    .color(theme.field_hint())
                    .a11y_hidden(),
            )
    }

    /// Style a Hobel text input, preserving its edit model, key handlers and semantics.
    pub fn style(input: El, theme: &FluentTheme) -> El {
        input
            .px(10.0)
            .radius(4.0)
            .fill(theme.field_fill)
            .border(1.0, theme.field_stroke)
            .hover_fill(theme.surface())
            .focus_within_flat()
            .focus_within_underline(
                2.0,
                if theme.forced_colors() {
                    theme.focus()
                } else {
                    theme.accent()
                },
            )
            .selection_style(theme.text_selection())
            .color(theme.text())
            .caret_color(theme.text())
    }
}
