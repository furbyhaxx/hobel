use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::machine::{
    DEFAULT_SKIP_BACKWARD_SECS, DEFAULT_SKIP_FORWARD_SECS, Effect, Event, FocusState, State, step,
};
use super::{AudioFocusEvent, MediaAction, MediaControls, MediaMetadata, MediaPlaybackStatus};

fn collect(effects: hobel_core::machine::Effects<Effect>) -> Vec<Effect> {
    effects.into_iter().collect()
}

#[test]
fn user_or_route_cancellation_invalidates_a_pending_grant() {
    for cancel in [
        Event::OsAction(MediaAction::Pause),
        Event::OsAction(MediaAction::Stop),
        Event::OsFocus(AudioFocusEvent::BecomingNoisy),
        Event::CancelResume,
        Event::StopSession,
    ] {
        let mut state = State::default();
        step(&mut state, Event::RequestDeferred(9));
        assert!(collect(step(&mut state, cancel)).contains(&Effect::AbandonOsFocus));
        assert!(
            collect(step(
                &mut state,
                Event::FocusResult {
                    attempt: 9,
                    granted: true
                }
            ))
            .is_empty()
        );
        assert_eq!(state.focus, FocusState::Unfocused);
    }
}

#[test]
fn deferred_focus_fences_replies_and_withholds_playing() {
    let mut state = State::default();
    assert_eq!(
        collect(step(&mut state, Event::RequestDeferred(1))),
        vec![Effect::RequestDeferred(1)]
    );
    assert!(collect(step(&mut state, Event::RequestDeferred(2))).is_empty());
    let playing = Event::SetPlayback {
        status: MediaPlaybackStatus::Playing,
        position_secs: 4.0,
        rate: 1.25,
    };
    assert!(collect(step(&mut state, playing.clone())).is_empty());
    assert_eq!(state.playback.status, MediaPlaybackStatus::Stopped);
    let reply = |attempt, granted| Event::FocusResult { attempt, granted };
    assert_eq!(
        collect(step(&mut state, reply(1, false))),
        vec![Effect::EmitAction(MediaAction::FocusLost)]
    );
    step(&mut state, Event::RequestDeferred(3));
    step(&mut state, Event::AbandonFocus);
    step(&mut state, Event::RequestDeferred(4));
    assert!(collect(step(&mut state, reply(3, true))).is_empty());
    step(&mut state, playing);
    assert_eq!(
        collect(step(&mut state, reply(4, true))),
        vec![
            Effect::EmitAction(MediaAction::FocusGained),
            Effect::SyncPlayback
        ]
    );
    assert_eq!(state.playback.status, MediaPlaybackStatus::Playing);
    assert!(collect(step(&mut state, reply(4, true))).is_empty());
}

#[test]
fn playing_requests_focus_and_syncs_playback() {
    let mut state = State::default();
    let effects = collect(step(
        &mut state,
        Event::SetPlayback {
            status: MediaPlaybackStatus::Playing,
            position_secs: 42.5,
            rate: 1.5,
        },
    ));
    assert_eq!(state.focus, FocusState::Focused);
    assert_eq!(state.playback.status, MediaPlaybackStatus::Playing);
    assert_eq!(state.playback.position_secs, 42.5);
    assert_eq!(state.playback.rate, 1.5);
    assert_eq!(effects, vec![Effect::RequestOsFocus, Effect::SyncPlayback]);
}

#[test]
fn transient_focus_loss_pauses_and_regain_resumes() {
    let mut state = State::default();
    step(
        &mut state,
        Event::SetPlayback {
            status: MediaPlaybackStatus::Playing,
            position_secs: 10.0,
            rate: 1.0,
        },
    );

    let lost = collect(step(
        &mut state,
        Event::OsFocus(AudioFocusEvent::LostTransient),
    ));
    assert_eq!(
        state.focus,
        FocusState::TransientLoss {
            resume_on_gain: true
        }
    );
    assert_eq!(
        lost,
        vec![
            Effect::EmitAction(MediaAction::FocusLostTransient),
            Effect::EmitAction(MediaAction::Pause)
        ]
    );
    step(
        &mut state,
        Event::SetPlayback {
            status: MediaPlaybackStatus::Paused,
            position_secs: 12.0,
            rate: 1.0,
        },
    );

    let gained = collect(step(&mut state, Event::OsFocus(AudioFocusEvent::Gained)));
    assert_eq!(state.focus, FocusState::Focused);
    assert_eq!(
        gained,
        vec![
            Effect::EmitAction(MediaAction::FocusGained),
            Effect::EmitAction(MediaAction::Play)
        ]
    );
}

#[test]
fn manual_pause_during_transient_loss_does_not_auto_resume() {
    let mut state = State::default();
    step(
        &mut state,
        Event::SetPlayback {
            status: MediaPlaybackStatus::Playing,
            position_secs: 10.0,
            rate: 1.0,
        },
    );
    step(&mut state, Event::OsFocus(AudioFocusEvent::LostTransient));
    assert_eq!(
        state.focus,
        FocusState::TransientLoss {
            resume_on_gain: true
        }
    );

    // User manually pauses while focus is transiently lost.
    step(&mut state, Event::CancelResume);
    step(
        &mut state,
        Event::SetPlayback {
            status: MediaPlaybackStatus::Paused,
            position_secs: 10.0,
            rate: 1.0,
        },
    );
    assert_eq!(
        state.focus,
        FocusState::TransientLoss {
            resume_on_gain: false
        }
    );

    let gained = collect(step(&mut state, Event::OsFocus(AudioFocusEvent::Gained)));
    assert_eq!(state.focus, FocusState::Focused);
    assert_eq!(gained, vec![Effect::EmitAction(MediaAction::FocusGained)]);
}

#[test]
fn os_pause_during_transient_loss_clears_auto_resume() {
    let mut state = State::default();
    step(
        &mut state,
        Event::SetPlayback {
            status: MediaPlaybackStatus::Playing,
            position_secs: 5.0,
            rate: 1.0,
        },
    );
    step(&mut state, Event::OsFocus(AudioFocusEvent::LostTransient));
    let paused = collect(step(&mut state, Event::OsAction(MediaAction::Pause)));
    assert_eq!(paused, vec![Effect::EmitAction(MediaAction::Pause)]);
    assert_eq!(
        state.focus,
        FocusState::TransientLoss {
            resume_on_gain: false
        }
    );

    let gained = collect(step(&mut state, Event::OsFocus(AudioFocusEvent::Gained)));
    assert_eq!(gained, vec![Effect::EmitAction(MediaAction::FocusGained)]);
}

#[test]
fn permanent_focus_loss_pauses_and_never_auto_resumes() {
    let mut state = State::default();
    step(
        &mut state,
        Event::SetPlayback {
            status: MediaPlaybackStatus::Playing,
            position_secs: 20.0,
            rate: 1.0,
        },
    );

    let lost = collect(step(&mut state, Event::OsFocus(AudioFocusEvent::Lost)));
    assert_eq!(state.focus, FocusState::Unfocused);
    assert_eq!(
        lost,
        vec![
            Effect::EmitAction(MediaAction::FocusLost),
            Effect::EmitAction(MediaAction::Pause)
        ]
    );

    let gained = collect(step(&mut state, Event::OsFocus(AudioFocusEvent::Gained)));
    assert_eq!(state.focus, FocusState::Focused);
    assert_eq!(gained, vec![Effect::EmitAction(MediaAction::FocusGained)]);
}

#[test]
fn ducking_and_unducking_emit_matching_actions() {
    let mut state = State::default();
    step(
        &mut state,
        Event::SetPlayback {
            status: MediaPlaybackStatus::Playing,
            position_secs: 0.0,
            rate: 1.0,
        },
    );

    let duck = collect(step(&mut state, Event::OsFocus(AudioFocusEvent::Duck)));
    assert_eq!(state.focus, FocusState::Ducked);
    assert_eq!(duck, vec![Effect::EmitAction(MediaAction::FocusDuck(true))]);

    // Duplicate duck is a no-op.
    assert!(collect(step(&mut state, Event::OsFocus(AudioFocusEvent::Duck))).is_empty());

    let gain = collect(step(&mut state, Event::OsFocus(AudioFocusEvent::Gained)));
    assert_eq!(state.focus, FocusState::Focused);
    assert_eq!(
        gain,
        vec![
            Effect::EmitAction(MediaAction::FocusDuck(false)),
            Effect::EmitAction(MediaAction::FocusGained),
        ]
    );
}

#[test]
fn becoming_noisy_pauses_when_playing_and_does_not_auto_resume() {
    let mut state = State::default();
    step(
        &mut state,
        Event::SetPlayback {
            status: MediaPlaybackStatus::Playing,
            position_secs: 15.0,
            rate: 1.0,
        },
    );
    let noisy = collect(step(
        &mut state,
        Event::OsFocus(AudioFocusEvent::BecomingNoisy),
    ));
    assert_eq!(
        noisy,
        vec![
            Effect::EmitAction(MediaAction::BecomingNoisy),
            Effect::EmitAction(MediaAction::Pause)
        ]
    );

    // When already paused, BecomingNoisy only notifies without an extra Pause.
    step(
        &mut state,
        Event::SetPlayback {
            status: MediaPlaybackStatus::Paused,
            position_secs: 15.0,
            rate: 1.0,
        },
    );
    let noisy_paused = collect(step(
        &mut state,
        Event::OsFocus(AudioFocusEvent::BecomingNoisy),
    ));
    assert_eq!(
        noisy_paused,
        vec![Effect::EmitAction(MediaAction::BecomingNoisy)]
    );
}

#[test]
fn metadata_skip_and_seek_updates_validate_inputs() {
    let mut state = State::default();
    assert_eq!(state.skip_backward_secs, DEFAULT_SKIP_BACKWARD_SECS);
    assert_eq!(state.skip_forward_secs, DEFAULT_SKIP_FORWARD_SECS);

    let meta = MediaMetadata::new("Chapter 1")
        .artist("Narrator")
        .album("Book")
        .duration(3600.0)
        .artwork_url("https://example.com/cover.png");
    assert_eq!(
        collect(step(&mut state, Event::SetMetadata(meta.clone()))),
        vec![Effect::SyncMetadata]
    );
    // Identical metadata produces no redundant sync.
    assert!(collect(step(&mut state, Event::SetMetadata(meta))).is_empty());

    // Invalid skip intervals fall back to defaults.
    let skips = collect(step(
        &mut state,
        Event::SetSkipIntervals {
            backward_secs: 10.0,
            forward_secs: 45.0,
        },
    ));
    assert_eq!(skips, vec![Effect::SyncSkipIntervals]);
    assert_eq!(state.skip_backward_secs, 10.0);
    assert_eq!(state.skip_forward_secs, 45.0);

    // Seek sanitization clamps negative/NaN SeekTo to 0 and drops non-finite SeekBy.
    assert_eq!(
        collect(step(&mut state, Event::OsAction(MediaAction::SeekTo(-5.0)))),
        vec![Effect::EmitAction(MediaAction::SeekTo(0.0))]
    );
    assert!(
        collect(step(
            &mut state,
            Event::OsAction(MediaAction::SeekBy(f64::NAN))
        ))
        .is_empty()
    );
    assert_eq!(
        collect(step(&mut state, Event::OsAction(MediaAction::SeekBy(30.0)))),
        vec![Effect::EmitAction(MediaAction::SeekBy(30.0))]
    );
}

#[test]
fn stop_session_abandons_focus_and_stops_os_session() {
    let mut state = State::default();
    step(
        &mut state,
        Event::SetPlayback {
            status: MediaPlaybackStatus::Playing,
            position_secs: 12.0,
            rate: 1.0,
        },
    );
    let stopped = collect(step(&mut state, Event::StopSession));
    assert_eq!(state.focus, FocusState::Unfocused);
    assert_eq!(state.playback.status, MediaPlaybackStatus::Stopped);
    assert_eq!(stopped, vec![Effect::AbandonOsFocus, Effect::StopOsSession]);
}

#[test]
fn media_controls_waker_fires_and_drains_actions() {
    let controls = MediaControls::new("OpenAudible");
    let wakes = Arc::new(AtomicUsize::new(0));
    let wakes_clone = Arc::clone(&wakes);
    controls.set_waker(Arc::new(move || {
        wakes_clone.fetch_add(1, Ordering::Relaxed);
    }));

    controls.set_metadata(
        MediaMetadata::new("Prologue")
            .artist("Author")
            .duration(600.0),
    );
    controls.set_playback(MediaPlaybackStatus::Playing, 12.0, 1.25);
    assert_eq!(controls.playback_status(), MediaPlaybackStatus::Playing);
    assert_eq!(controls.focus_state(), FocusState::Focused);
    assert_eq!(wakes.load(Ordering::Relaxed), 0);

    controls.dispatch_action(MediaAction::SeekBy(30.0));
    controls.dispatch_focus(AudioFocusEvent::BecomingNoisy);
    assert_eq!(wakes.load(Ordering::Relaxed), 2);

    let actions = controls.take_actions();
    assert_eq!(
        actions,
        vec![
            MediaAction::SeekBy(30.0),
            MediaAction::BecomingNoisy,
            MediaAction::Pause,
        ]
    );
    assert!(controls.take_actions().is_empty());

    controls.stop();
    assert_eq!(controls.playback_status(), MediaPlaybackStatus::Stopped);
    assert_eq!(controls.focus_state(), FocusState::Unfocused);
}

#[cfg(all(target_os = "linux", feature = "dbus"))]
#[test]
fn mpris_bus_name_sanitizes_app_name() {
    use super::linux::mpris_bus_name;
    assert_eq!(
        mpris_bus_name("Open Audible!", 42),
        "org.mpris.MediaPlayer2.Open_Audible.instance42"
    );
    assert_eq!(
        mpris_bus_name("123-player", 7),
        "org.mpris.MediaPlayer2.hobel_123_player.instance7"
    );
    assert_eq!(
        mpris_bus_name("   ", 9),
        "org.mpris.MediaPlayer2.hobel_.instance9"
    );
}
