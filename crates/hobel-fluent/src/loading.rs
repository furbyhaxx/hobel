//! Fluent skeletons and progress for an unknown duration.

use hobel::{Cx, Cycle, El};
use hobel_kit::Kit;

use crate::{FluentTheme, ProgressRing};

/// A placeholder. Sized like the content it will replace and hidden from assistive technology.
pub struct Skeleton {
    shape: hobel_kit::Skeleton,
    pulse: bool,
}

impl Skeleton {
    pub fn line(width_fraction: f32, height: f32) -> Self {
        Self {
            shape: hobel_kit::Skeleton::line(width_fraction, height),
            pulse: false,
        }
    }

    pub fn circle(diameter: f32) -> Self {
        Self {
            shape: hobel_kit::Skeleton::circle(diameter),
            pulse: false,
        }
    }

    pub fn rectangle(height: f32) -> Self {
        Self {
            shape: hobel_kit::Skeleton::rectangle(height, 6.0),
            pulse: false,
        }
    }

    /// Uses a synchronized pulse while visible. The reduced-motion and contrast treatments are still.
    pub fn pulse(mut self) -> Self {
        self.pulse = true;
        self
    }

    pub fn build<S>(self, theme: &FluentTheme, cx: &Cx<S>) -> El {
        let fill = theme.surface().mix(theme.stroke, 0.24);
        let visual = self.shape.build_with(fill);
        if theme.forced_colors() {
            return visual.outline(1.0, -1.0, theme.stroke);
        }
        if self.pulse && !cx.is_reduced_motion() {
            return visual.cycle(Cycle {
                period: 1.6,
                phase: 0.0,
                stops: &[(0.0, 0.76), (0.5, 1.0), (1.0, 0.76)],
                still: 1.0,
                fps: Cycle::DISPLAY_RATE,
            });
        }
        visual
    }
}

/// A circular activity indicator for work with unknown progress.
pub struct Spinner {
    label: String,
    size: f32,
}

impl Spinner {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            size: 24.0,
        }
    }

    pub fn size(mut self, points: f32) -> Self {
        if points.is_finite() && points > 0.0 {
            self.size = points;
        }
        self
    }

    pub fn build(self, kit: &Kit) -> El {
        ProgressRing::build(&self.label, None, self.size, kit)
    }
}
