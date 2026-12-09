//! A themed surface for related content.

use rune::{Color, El, col};

use crate::FluentTheme;

/// A lightly outlined surface that groups related content.
pub struct Panel;

impl Panel {
    /// Use the returned column as a container for headings, controls, or list rows.
    pub fn surface(theme: &FluentTheme) -> El {
        col().radius(8.0).fill(theme.surface).outline(
            1.0,
            -1.0,
            if theme.forced_colors {
                theme.stroke
            } else {
                theme.text.alpha(0.08)
            },
        )
    }

    /// A separator between rows on a panel surface.
    pub fn separator_color(theme: &FluentTheme) -> Color {
        if theme.forced_colors {
            theme.stroke
        } else {
            theme.text.alpha(0.12)
        }
    }
}
