//! Compact indicators attached to destinations and controls.

use hobel::{El, Icon, el, icon, row, text};

use crate::FluentTheme;

enum Mark {
    Dot,
    Count { total: u64, maximum: u64 },
    Icon(&'static Icon),
}

/// A non-interactive update, count or status marker. Supply an accessible description,
/// including the full count when the display is abbreviated.
pub struct InfoBadge {
    mark: Mark,
    label: String,
}

impl InfoBadge {
    pub fn dot(label: impl Into<String>) -> Self {
        Self {
            mark: Mark::Dot,
            label: label.into(),
        }
    }

    pub fn count(total: u64, label: impl Into<String>) -> Self {
        Self {
            mark: Mark::Count { total, maximum: 99 },
            label: label.into(),
        }
    }

    pub fn icon(glyph: &'static Icon, label: impl Into<String>) -> Self {
        Self {
            mark: Mark::Icon(glyph),
            label: label.into(),
        }
    }

    /// Changes the display limit. Below or at the limit, the entire number is shown.
    pub fn maximum(mut self, limit: u64) -> Self {
        if let Mark::Count { maximum, .. } = &mut self.mark {
            *maximum = limit;
        }
        self
    }

    pub fn build(self, theme: &FluentTheme) -> El {
        self.visual(theme).role("img").label(self.label)
    }

    /// Adds the badge to a destination's content and exposes its meaning as that
    /// destination's description. Keep the destination's own accessible label.
    pub fn attach(self, destination: El, theme: &FluentTheme) -> El {
        destination
            .child(self.visual(theme).a11y_hidden())
            .description(self.label)
    }

    fn visual(&self, theme: &FluentTheme) -> El {
        let base = row()
            .key("info-badge")
            .min_w(16.0)
            .min_h(16.0)
            .center()
            .radius(999.0)
            .fill(theme.accent());
        match self.mark {
            Mark::Dot => el()
                .key("info-badge")
                .size(4.0, 4.0)
                .radius(2.0)
                .fill(theme.accent()),
            Mark::Count { total, maximum } => {
                let shown = if total > maximum {
                    format!("{maximum}+")
                } else {
                    total.to_string()
                };
                base.px(4.0).child(
                    text(shown)
                        .font(FluentTheme::CAPTION)
                        .color(theme.on_accent)
                        .a11y_hidden(),
                )
            }
            Mark::Icon(glyph) => base.child(icon(glyph, 10.0).color(theme.on_accent).a11y_hidden()),
        }
    }
}
