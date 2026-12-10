//! A themed surface for related content.

use hobel::{Color, El, col};

use crate::FluentTheme;

/// A lightly outlined surface that groups related content.
pub struct Panel;

impl Panel {
    /// Use the returned column as a container for headings, controls, or list rows.
    pub fn surface(theme: &FluentTheme) -> El {
        let panel = col().radius(8.0).fill(theme.surface);
        if theme.forced_colors {
            panel.outline(1.0, -1.0, theme.stroke)
        } else {
            panel
        }
    }

    /// A separator between rows on a panel surface.
    pub fn separator_color(theme: &FluentTheme) -> Color {
        if theme.forced_colors {
            theme.stroke
        } else {
            theme.canvas
        }
    }
}
