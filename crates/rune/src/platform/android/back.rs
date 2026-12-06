//! Predictive Back commits to Rune only when Android invokes the callback.

use crate::machine::Effects;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum State {
    #[default]
    Idle,
    Tracking { progress: f32 },
}

impl State {
    pub(super) fn tracking(self) -> bool { matches!(self, Self::Tracking { .. }) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Event {
    Start,
    Progress(f32),
    Cancel,
    Commit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Effect {
    DispatchBack,
}

pub(super) fn step(state: &mut State, event: Event) -> Effects<Effect> {
    let mut effects = Effects::none();
    match event {
        Event::Start => *state = State::Tracking { progress: 0.0 },
        Event::Progress(progress) if progress.is_finite() && state.tracking() => {
            *state = State::Tracking { progress: progress.clamp(0.0, 1.0) };
        }
        Event::Progress(_) => {}
        Event::Cancel => *state = State::Idle,
        Event::Commit => {
            *state = State::Idle;
            // Android also invokes this callback for button and keyboard Back, with no start.
            effects.push(Effect::DispatchBack);
        }
    }
    effects
}

#[cfg(test)]
#[path = "back_tests.rs"]
mod tests;
