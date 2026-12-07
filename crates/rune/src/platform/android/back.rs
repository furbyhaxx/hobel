//! Predictive Back gesture state machine.
//!
//! Tracks Android's `OnBackAnimationCallback` lifecycle (`Start` -> `Progress` -> `Cancel` |
//! `Commit`), forwarding normalized `progress` (`0.0..=1.0`) and [`BackEdge`] into the runtime's
//! live channels without rebuilding views, springing smoothly back on `Cancel`, and dispatching
//! Back only on `Commit`.

use crate::machine::Effects;
use crate::BackEdge;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum State {
    #[default]
    Idle,
    Tracking {
        progress: f32,
        edge: BackEdge,
    },
}

impl State {
    pub(super) fn tracking(self) -> bool {
        matches!(self, Self::Tracking { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Event {
    Start { progress: f32, edge: BackEdge },
    Progress { progress: f32, edge: BackEdge },
    Cancel,
    Commit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Effect {
    UpdateGesture { progress: f32, edge: BackEdge },
    EndGesture { committed: bool },
    DispatchBack,
}

pub(super) fn step(state: &mut State, event: Event) -> Effects<Effect> {
    let mut effects = Effects::none();
    match event {
        Event::Start { progress, edge } => {
            let p = if progress.is_finite() {
                progress.clamp(0.0, 1.0)
            } else {
                0.0
            };
            *state = State::Tracking { progress: p, edge };
            effects.push(Effect::UpdateGesture { progress: p, edge });
        }
        Event::Progress { progress, edge } if progress.is_finite() && state.tracking() => {
            let p = progress.clamp(0.0, 1.0);
            *state = State::Tracking { progress: p, edge };
            effects.push(Effect::UpdateGesture { progress: p, edge });
        }
        Event::Progress { .. } => {}
        Event::Cancel => {
            if state.tracking() {
                *state = State::Idle;
                effects.push(Effect::EndGesture { committed: false });
            }
        }
        Event::Commit => {
            let was_tracking = state.tracking();
            *state = State::Idle;
            if was_tracking {
                effects.push(Effect::EndGesture { committed: true });
            }
            // Android also invokes this callback for button and keyboard Back, with no start.
            effects.push(Effect::DispatchBack);
        }
    }
    effects
}

#[cfg(test)]
#[path = "back_tests.rs"]
mod tests;
