pub(crate) mod refresh;
pub(crate) mod scaffold;
pub(crate) mod sheet;
pub(crate) mod swipe;
pub(crate) mod widgets;

use crate::{ControlSize, Kit};

fn touch_metrics(k: &Kit) -> bool {
    k.icon_button_metrics(ControlSize::Regular).size >= 44.0 || k.button_metrics(ControlSize::Regular).height >= 44.0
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
