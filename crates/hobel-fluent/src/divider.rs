//! Fluent separators between related content.

use hobel::{El, Orientation, col, row};

use crate::{FluentTheme, Panel};

/// A horizontal or vertical separator with optional inset and decorative treatment.
pub struct Divider {
    orientation: Orientation,
    inset: f32,
    decorative: bool,
}

impl Divider {
    pub fn horizontal() -> Self {
        Self {
            orientation: Orientation::Horizontal,
            inset: 0.0,
            decorative: false,
        }
    }

    pub fn vertical() -> Self {
        Self {
            orientation: Orientation::Vertical,
            ..Self::horizontal()
        }
    }

    /// Inset both ends along the separator's axis.
    pub fn inset(mut self, points: f32) -> Self {
        self.inset = points.max(0.0);
        self
    }

    /// Hide a rule whose surrounding content already communicates the grouping.
    pub fn decorative(mut self) -> Self {
        self.decorative = true;
        self
    }

    pub fn build(self, theme: &FluentTheme) -> El {
        let vertical = self.orientation == Orientation::Vertical;
        let base = if vertical {
            hobel_kit::Divider::vertical()
        } else {
            hobel_kit::Divider::horizontal()
        };
        let line = base.build_with(Panel::separator_color(theme), 1.0);
        let line = if self.decorative {
            line.a11y_hidden()
        } else {
            line
        };
        if self.inset == 0.0 {
            return line;
        }
        if vertical {
            row().h_full().py(self.inset).child(line)
        } else {
            col().w_full().px(self.inset).child(line)
        }
    }
}
