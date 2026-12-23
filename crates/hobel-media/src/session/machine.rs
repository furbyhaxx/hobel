//! Pure state machine for [`MediaControls`](super::MediaControls).
//!
//! Tracks playback phase, audio focus mode (including ducking and transient loss), metadata,
//! skip intervals, and queued actions without touching any OS API directly.

use super::{AudioFocusEvent, MediaAction, MediaMetadata, MediaPlaybackStatus};
use hobel_core::machine::Effects;

/// Default backward skip interval in seconds (tuned for audiobooks/podcasts).
pub const DEFAULT_SKIP_BACKWARD_SECS: f64 = 15.0;
/// Default forward skip interval in seconds (tuned for audiobooks/podcasts).
pub const DEFAULT_SKIP_FORWARD_SECS: f64 = 30.0;

/// Audio focus mode carried by [`State`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusState {
    /// No audio focus is currently held.
    #[default]
    Unfocused,
    /// Waiting for the OS to answer. Only the matching attempt may authorize output.
    Pending { attempt: u32, publish_playing: bool },
    /// Full audio focus is held.
    Focused,
    /// Audio focus is temporarily ducked (lower output volume).
    Ducked,
    /// Audio focus was transiently lost (e.g. phone call or navigation prompt).
    /// `resume_on_gain` records whether playback should resume when focus returns;
    /// it clears if the user explicitly pauses or stops while focus is lost.
    TransientLoss { resume_on_gain: bool },
}

/// Playback snapshot synchronized with platform media controls.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaybackSnapshot {
    pub status: MediaPlaybackStatus,
    pub position_secs: f64,
    pub rate: f64,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            status: MediaPlaybackStatus::Stopped,
            position_secs: 0.0,
            rate: 1.0,
        }
    }
}

/// Complete state of a media session.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub playback: PlaybackSnapshot,
    pub focus: FocusState,
    pub metadata: Option<MediaMetadata>,
    pub skip_backward_secs: f64,
    pub skip_forward_secs: f64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            playback: PlaybackSnapshot::default(),
            focus: FocusState::Unfocused,
            metadata: None,
            skip_backward_secs: DEFAULT_SKIP_BACKWARD_SECS,
            skip_forward_secs: DEFAULT_SKIP_FORWARD_SECS,
        }
    }
}

/// Inputs to [`step`].
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// App updated the active track metadata.
    SetMetadata(MediaMetadata),
    /// App updated playback status, position (seconds), and speed rate.
    SetPlayback {
        status: MediaPlaybackStatus,
        position_secs: f64,
        rate: f64,
    },
    /// App updated the backward/forward skip intervals (seconds).
    SetSkipIntervals {
        backward_secs: f64,
        forward_secs: f64,
    },
    /// Request focus from a backend that reports its answer asynchronously.
    RequestDeferred(u32),
    /// Platform reply to a deferred request.
    FocusResult { attempt: u32, granted: bool },
    /// User paused locally, rather than acknowledging an interruption.
    CancelResume,
    /// App requested audio focus.
    RequestFocus,
    /// App abandoned audio focus.
    AbandonFocus,
    /// App stopped the session (releases focus and tears down foreground notification).
    StopSession,
    /// OS or media key dispatched a transport command.
    OsAction(MediaAction),
    /// OS delivered an audio focus change or noisy-output event.
    OsFocus(AudioFocusEvent),
}

/// Side effects requested by [`step`].
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Push updated metadata to the platform backend.
    SyncMetadata,
    /// Push updated playback state/position/rate to the platform backend.
    SyncPlayback,
    /// Push updated skip intervals to the platform backend.
    SyncSkipIntervals,
    /// Submit an asynchronous request with this identifier.
    RequestDeferred(u32),
    /// Request OS audio focus.
    RequestOsFocus,
    /// Abandon OS audio focus.
    AbandonOsFocus,
    /// Stop the platform media session / foreground service.
    StopOsSession,
    /// Enqueue a [`MediaAction`] for the app and fire its waker.
    EmitAction(MediaAction),
}

/// Advances the media session state machine by one [`Event`].
pub fn step(state: &mut State, event: Event) -> Effects<Effect> {
    match event {
        Event::SetMetadata(meta) => {
            let changed = state.metadata.as_ref() != Some(&meta);
            state.metadata = Some(meta);
            if changed {
                Effects::one(Effect::SyncMetadata)
            } else {
                Effects::none()
            }
        }
        Event::SetPlayback {
            status,
            position_secs,
            rate,
        } => {
            let position_secs = sanitize_non_negative(position_secs);
            let rate = sanitize_rate(rate);
            let mut effects = Effects::none();
            if status == MediaPlaybackStatus::Stopped {
                effects = cancel_resume(state);
            }
            if let FocusState::Pending {
                publish_playing, ..
            } = &mut state.focus
            {
                *publish_playing = status == MediaPlaybackStatus::Playing;
                if *publish_playing {
                    state.playback.position_secs = position_secs;
                    state.playback.rate = rate;
                    return effects;
                }
            }
            if status == MediaPlaybackStatus::Playing && state.focus == FocusState::Unfocused {
                state.focus = FocusState::Focused;
                effects.push(Effect::RequestOsFocus);
            }
            state.playback = PlaybackSnapshot {
                status,
                position_secs,
                rate,
            };
            effects.push(Effect::SyncPlayback);
            effects
        }
        Event::SetSkipIntervals {
            backward_secs,
            forward_secs,
        } => {
            let backward_secs = sanitize_positive(backward_secs, DEFAULT_SKIP_BACKWARD_SECS);
            let forward_secs = sanitize_positive(forward_secs, DEFAULT_SKIP_FORWARD_SECS);
            let changed = (state.skip_backward_secs - backward_secs).abs() > f64::EPSILON
                || (state.skip_forward_secs - forward_secs).abs() > f64::EPSILON;
            state.skip_backward_secs = backward_secs;
            state.skip_forward_secs = forward_secs;
            if changed {
                Effects::one(Effect::SyncSkipIntervals)
            } else {
                Effects::none()
            }
        }
        Event::CancelResume => cancel_resume(state),
        Event::RequestDeferred(attempt) => {
            if !matches!(
                state.focus,
                FocusState::Unfocused | FocusState::TransientLoss { .. }
            ) {
                return Effects::none();
            }
            state.focus = FocusState::Pending {
                attempt,
                publish_playing: false,
            };
            Effects::one(Effect::RequestDeferred(attempt))
        }
        Event::FocusResult { attempt, granted } => {
            let FocusState::Pending {
                attempt: current,
                publish_playing,
            } = state.focus
            else {
                return Effects::none();
            };
            if current != attempt {
                return Effects::none();
            }
            if !granted {
                state.focus = FocusState::Unfocused;
                return step_os_focus(state, AudioFocusEvent::Lost);
            }
            state.focus = FocusState::Focused;
            let mut effects = Effects::one(Effect::EmitAction(MediaAction::FocusGained));
            if publish_playing {
                state.playback.status = MediaPlaybackStatus::Playing;
                effects.push(Effect::SyncPlayback);
            }
            effects
        }
        Event::RequestFocus => {
            if !matches!(
                state.focus,
                FocusState::Unfocused | FocusState::TransientLoss { .. }
            ) {
                return Effects::none();
            }
            state.focus = FocusState::Focused;
            Effects::one(Effect::RequestOsFocus)
        }
        Event::AbandonFocus => {
            if state.focus == FocusState::Unfocused {
                return Effects::none();
            }
            state.focus = FocusState::Unfocused;
            Effects::one(Effect::AbandonOsFocus)
        }
        Event::StopSession => {
            let mut effects = Effects::none();
            if state.focus != FocusState::Unfocused {
                state.focus = FocusState::Unfocused;
                effects.push(Effect::AbandonOsFocus);
            }
            state.playback.status = MediaPlaybackStatus::Stopped;
            effects.push(Effect::StopOsSession);
            effects
        }
        Event::OsAction(action) => step_os_action(state, action),
        Event::OsFocus(focus_event) => step_os_focus(state, focus_event),
    }
}

fn cancel_resume(state: &mut State) -> Effects<Effect> {
    match &mut state.focus {
        FocusState::Pending { .. } => {
            state.focus = FocusState::Unfocused;
            return Effects::one(Effect::AbandonOsFocus);
        }
        FocusState::TransientLoss { resume_on_gain } => *resume_on_gain = false,
        _ => {}
    }
    Effects::none()
}

fn step_os_action(state: &mut State, action: MediaAction) -> Effects<Effect> {
    match action {
        MediaAction::Pause | MediaAction::Stop => {
            let mut effects = cancel_resume(state);
            effects.push(Effect::EmitAction(action));
            effects
        }
        MediaAction::FocusLost => step_os_focus(state, AudioFocusEvent::Lost),
        MediaAction::FocusLostTransient => step_os_focus(state, AudioFocusEvent::LostTransient),
        MediaAction::FocusDuck(true) => step_os_focus(state, AudioFocusEvent::Duck),
        MediaAction::FocusDuck(false) | MediaAction::FocusGained => {
            step_os_focus(state, AudioFocusEvent::Gained)
        }
        MediaAction::BecomingNoisy => step_os_focus(state, AudioFocusEvent::BecomingNoisy),
        MediaAction::SeekTo(pos) => Effects::one(Effect::EmitAction(MediaAction::SeekTo(
            sanitize_non_negative(pos),
        ))),
        MediaAction::SeekBy(delta) => {
            if !delta.is_finite() {
                return Effects::none();
            }
            Effects::one(Effect::EmitAction(MediaAction::SeekBy(delta)))
        }
        other => Effects::one(Effect::EmitAction(other)),
    }
}

fn step_os_focus(state: &mut State, event: AudioFocusEvent) -> Effects<Effect> {
    // A focus change reports on a granted request. None exists until the pending reply arrives,
    // so only a route change, which cancels the request, applies.
    if matches!(state.focus, FocusState::Pending { .. }) && event != AudioFocusEvent::BecomingNoisy
    {
        return Effects::none();
    }
    match event {
        AudioFocusEvent::Lost => {
            let was_ducked = state.focus == FocusState::Ducked;
            state.focus = FocusState::Unfocused;
            let mut effects = Effects::none();
            if was_ducked {
                effects.push(Effect::EmitAction(MediaAction::FocusDuck(false)));
            }
            effects.push(Effect::EmitAction(MediaAction::FocusLost));
            if state.playback.status == MediaPlaybackStatus::Playing {
                effects.push(Effect::EmitAction(MediaAction::Pause));
            }
            effects
        }
        AudioFocusEvent::LostTransient => {
            if matches!(state.focus, FocusState::TransientLoss { .. }) {
                return Effects::none();
            }
            let was_ducked = state.focus == FocusState::Ducked;
            state.focus = FocusState::TransientLoss {
                resume_on_gain: state.playback.status == MediaPlaybackStatus::Playing,
            };
            let mut effects = Effects::none();
            if was_ducked {
                effects.push(Effect::EmitAction(MediaAction::FocusDuck(false)));
            }
            effects.push(Effect::EmitAction(MediaAction::FocusLostTransient));
            if state.playback.status == MediaPlaybackStatus::Playing {
                effects.push(Effect::EmitAction(MediaAction::Pause));
            }
            effects
        }
        AudioFocusEvent::Duck => {
            if state.focus == FocusState::Ducked {
                return Effects::none();
            }
            state.focus = FocusState::Ducked;
            Effects::one(Effect::EmitAction(MediaAction::FocusDuck(true)))
        }
        AudioFocusEvent::Gained => {
            let prev = state.focus;
            state.focus = FocusState::Focused;
            let mut effects = Effects::none();
            if prev == FocusState::Ducked {
                effects.push(Effect::EmitAction(MediaAction::FocusDuck(false)));
            }
            effects.push(Effect::EmitAction(MediaAction::FocusGained));
            if matches!(
                prev,
                FocusState::TransientLoss {
                    resume_on_gain: true
                }
            ) {
                effects.push(Effect::EmitAction(MediaAction::Play));
            }
            effects
        }
        AudioFocusEvent::BecomingNoisy => {
            let mut effects = cancel_resume(state);
            effects.push(Effect::EmitAction(MediaAction::BecomingNoisy));
            if state.playback.status == MediaPlaybackStatus::Playing {
                effects.push(Effect::EmitAction(MediaAction::Pause));
            }
            effects
        }
    }
}

fn sanitize_non_negative(secs: f64) -> f64 {
    if secs.is_finite() && secs >= 0.0 {
        secs
    } else {
        0.0
    }
}

fn sanitize_rate(rate: f64) -> f64 {
    if rate.is_finite() && rate > 0.0 {
        rate
    } else {
        1.0
    }
}

fn sanitize_positive(secs: f64, fallback: f64) -> f64 {
    if secs.is_finite() && secs > 0.0 {
        secs
    } else {
        fallback
    }
}
