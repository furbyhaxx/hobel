pub(crate) mod navigation_drawer;
pub(crate) mod pager;
pub(crate) mod refresh;
pub(crate) mod scaffold;
pub(crate) mod sheet;
pub(crate) mod swipe;
pub(crate) mod tool_dock;
pub(crate) mod wear;
pub(crate) mod widgets;

pub use pager::{Pager, PagerPhase, PagerState, SwipeableTabView};

use crate::{ControlSize, Kit};

pub(crate) fn touch_metrics(k: &Kit) -> bool {
    k.icon_button_metrics(ControlSize::Regular).size >= 44.0 || k.button_metrics(ControlSize::Regular).height >= 44.0
}

/// Scales a colour's existing alpha without boosting already-translucent palette tokens.
pub(crate) fn scale_alpha(c: hobel::Color, factor: f32) -> hobel::Color {
    c.alpha((c.a * factor).clamp(0.0, 1.0))
}

/// Subtle glass rim hairline suitable for floating frosted pills and overlays.
pub(crate) fn glass_rim(k: &Kit) -> hobel::Color {
    if k.dark { k.c.white.alpha(0.11) } else { k.c.black.alpha(0.08) }
}

/// Accent-coloured text on `fill` over `under`, shifted towards black or white until it reads.
pub(crate) fn accent_text(k: &Kit, fill: hobel::Color, under: hobel::Color) -> hobel::Color {
    if k.forced.is_some() {
        return k.c.text_accent;
    }
    crate::tokens::palette::readable(crate::over(fill, under), k.c.text_accent, 4.6)
}

/// High-contrast foreground ink (`white` or `black`) for an accent fill colour.
pub(crate) fn ink_on_accent(k: &Kit, fill: hobel::Color) -> hobel::Color {
    if fill.to_oklab()[0] > 0.72 { k.c.black } else { k.c.white }
}

#[derive(Default)]
struct Velocity {
    last: Option<(f32, f64)>,
    points_per_second: f32,
}

impl Velocity {
    fn sample(&mut self, points: f32, now: f64) {
        if let Some((before, at)) = self.last {
            if points == before {
                return;
            }
            if now > at {
                self.points_per_second = ((points - before) / (now - at) as f32).clamp(-4000.0, 4000.0);
            }
        }
        self.last = Some((points, now));
    }

    fn release(&self, now: f64) -> f32 {
        if self.last.is_some_and(|(_, at)| now - at <= 0.10) { self.points_per_second } else { 0.0 }
    }
}
