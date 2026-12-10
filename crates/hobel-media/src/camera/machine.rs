use hobel_core::machine::{Attempt, Effects};

use super::CameraState;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(any(
        test,
        target_os = "android",
        all(target_arch = "wasm32", feature = "web-video")
    )),
    allow(dead_code)
)]
pub(super) enum Failure {
    PermissionDenied,
    Unsupported,
    Failed(String),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum State {
    Stopped,
    Starting(Attempt),
    Running(Attempt),
    Failed(Failure),
}

impl State {
    pub(super) fn attempt(&self) -> Option<Attempt> {
        match self {
            Self::Starting(attempt) | Self::Running(attempt) => Some(*attempt),
            _ => None,
        }
    }

    pub(super) fn public(&self) -> CameraState {
        match self {
            Self::Stopped => CameraState::Stopped,
            Self::Starting(_) => CameraState::Starting,
            Self::Running(_) => CameraState::Running,
            Self::Failed(Failure::PermissionDenied) => CameraState::PermissionDenied,
            Self::Failed(Failure::Unsupported) => CameraState::Unsupported,
            Self::Failed(Failure::Failed(error)) => CameraState::Failed(error.clone()),
        }
    }
}

pub(super) enum Event {
    Start(Attempt),
    Stop,
    Opened(Attempt, Result<(), Failure>),
    Frame(Attempt),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Effect {
    Open(Attempt),
    Close(Option<Attempt>),
    Wake,
    Publish,
}

pub(super) fn step(state: &mut State, event: Event) -> Effects<Effect> {
    match (&*state, event) {
        (State::Stopped | State::Failed(_), Event::Start(attempt)) => {
            *state = State::Starting(attempt);
            Effects::one(Effect::Open(attempt))
        }
        (State::Stopped, Event::Stop) => Effects::none(),
        (_, Event::Stop) => {
            let attempt = state.attempt();
            *state = State::Stopped;
            Effects::one(Effect::Close(attempt))
        }
        (State::Starting(current), Event::Opened(attempt, Ok(()))) if *current == attempt => {
            *state = State::Running(attempt);
            Effects::one(Effect::Wake)
        }
        (_, Event::Opened(attempt, Err(failure))) if state.attempt() == Some(attempt) => {
            *state = State::Failed(failure);
            Effects::one(Effect::Close(Some(attempt)))
        }
        (State::Running(current), Event::Frame(attempt)) if *current == attempt => {
            Effects::one(Effect::Publish)
        }
        _ => Effects::none(),
    }
}
