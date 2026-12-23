//! Badge / tag (`@opencode/ui` data-display/badge) and Divider (`layout/divider`).

use hobel::{Color, El, Orientation, el, row, text};

use crate::Kit;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BadgeVariant {
    #[default]
    Neutral,
    Accent,
    Subtle,
}

pub struct Badge {
    label: String,
    variant: BadgeVariant,
    standard: bool,
    high_contrast: bool,
}

impl Badge {
    pub fn new(label: impl Into<String>) -> Badge {
        Badge { label: label.into(), variant: BadgeVariant::Neutral, standard: false, high_contrast: false }
    }
    pub fn variant(mut self, v: BadgeVariant) -> Self {
        self.variant = v;
        self
    }
    /// The older, larger tag (`appearance="standard"`).
    pub fn standard(mut self) -> Self {
        self.standard = true;
        self
    }
    /// A stronger border (`data-high-contrast`).
    pub fn high_contrast(mut self) -> Self {
        self.high_contrast = true;
        self
    }

    pub fn build(self, k: &Kit) -> El {
        let c = &k.c;
        let (fill, ink, border) = match self.variant {
            BadgeVariant::Neutral if self.standard => (c.surface_raised_base, c.std_text, Some(c.border_weak)),
            BadgeVariant::Neutral => {
                (c.layer_02, c.text_muted, Some(if self.high_contrast { c.border_strong } else { c.border_base }))
            }
            BadgeVariant::Accent => (c.bg_accent, c.text_contrast, None),
            BadgeVariant::Subtle => (c.layer_03, c.text_muted, None),
        };
        let (h, px, radius, font) = if self.standard {
            (18.0, 6.0, k.radius.xs, k.ty.text_small_medium)
        } else {
            let font = crate::leading(k.ty.small_medium, 11.0, 11.0);
            let larger = k.ty.small_medium.size > 11.0;
            let (px, radius) = if larger { (7.0, k.radius.sm) } else { (4.0, 2.0) };
            ((font.line_px() + 3.0).max(16.0), px, radius, font)
        };
        let e = row().role("status").label(self.label.clone()).center().gap(4.0).h(h).px(px).radius(radius).fill(fill);
        // A status: assistive technology announces a change to its label, politely.
        let e = e.child(text(self.label).font(font).color(ink).a11y_hidden());
        match border {
            Some(b) => e.border(0.5, b),
            None => e,
        }
    }
}

/// A 1 point rule (`Divider`), horizontal unless `vertical`.
pub struct Divider {
    vertical: bool,
}

impl Divider {
    pub fn horizontal() -> Divider {
        Divider { vertical: false }
    }
    pub fn vertical() -> Divider {
        Divider { vertical: true }
    }
    pub fn build(self, k: &Kit) -> El {
        self.visual(k.c.border_base, k.divider_thickness())
    }

    /// Paint the separator with a design system's own color and thickness.
    pub fn build_with(self, color: Color, thickness: f32) -> El {
        self.visual(color, thickness).orientation(if self.vertical {
            Orientation::Vertical
        } else {
            Orientation::Horizontal
        })
    }

    fn visual(&self, color: Color, thickness: f32) -> El {
        let e = el().role("separator").fill(color);
        if self.vertical { e.w(thickness).h_full() } else { e.h(thickness).w_full() }
    }
}
