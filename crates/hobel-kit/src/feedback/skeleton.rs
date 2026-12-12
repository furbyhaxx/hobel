//! Geometry for content placeholders. Status belongs to the containing region.

use hobel::{Color, El, el};

use crate::{Kit, tokens::metrics::non_neg};

enum Shape {
    Line { width: f32, height: f32 },
    Circle(f32),
    Block { height: f32, radius: f32 },
}

/// A non-interactive placeholder sized independently of the loading operation.
pub struct Skeleton(Shape);

impl Skeleton {
    pub fn line(width_fraction: f32, height: f32) -> Self {
        Self(Shape::Line { width: non_neg(width_fraction).min(1.0), height: non_neg(height) })
    }

    pub fn circle(diameter: f32) -> Self {
        Self(Shape::Circle(non_neg(diameter)))
    }

    pub fn rectangle(height: f32, radius: f32) -> Self {
        Self(Shape::Block { height: non_neg(height), radius: non_neg(radius) })
    }

    pub fn build(self, kit: &Kit) -> El {
        self.build_with(kit.c.layer_02)
    }

    pub fn build_with(self, color: Color) -> El {
        let visual = match self.0 {
            Shape::Line { width, height } => el().w_frac(width).h(height).radius(height / 2.0),
            Shape::Circle(diameter) => el().size(diameter, diameter).radius(diameter / 2.0),
            Shape::Block { height, radius } => el().w_full().h(height).radius(radius),
        };
        visual.fill(color).a11y_hidden()
    }
}
