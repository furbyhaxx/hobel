//! Circular activity and completion indicators.
use hobel::El;
use hobel_kit::{Kit, Loader, ProgressCircle};

/// A named progress indicator. Supply a fraction for known progress or None while waiting.
pub struct ProgressRing;

impl ProgressRing {
    pub fn build(label: &str, fraction: Option<f32>, size: f32, kit: &Kit) -> El {
        match fraction {
            Some(value) => ProgressCircle::new(value.clamp(0.0, 1.0))
                .label(label)
                .size(size)
                .color(kit.c.bg_accent)
                .build(kit),
            None => Loader::new()
                .size(size)
                .color(kit.c.bg_accent)
                .build(kit)
                .label(label),
        }
    }
}
