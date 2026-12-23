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

fn publish(status: MediaPlaybackStatus, position_secs: f64) -> Event {
    Event::SetPlayback {
        status,
        position_secs,
        rate: 1.0,
    }
}

fn emitted(effects: &[Effect], action: &MediaAction) -> usize {
    effects
        .iter()
        .filter(|effect| matches!(effect, Effect::EmitAction(sent) if sent == action))
        .count()
}

#[test]
fn focus_changes_cannot_answer_a_pending_request() {
    use AudioFocusEvent::{Duck, Gained, Lost, LostTransient};
    let pending = FocusState::Pending {
        attempt: 5,
        publish_playing: true,
    };
    let mut state = State::default();
    step(&mut state, Event::RequestDeferred(5));
    step(&mut state, publish(MediaPlaybackStatus::Playing, 3.0));
    for stray in [Gained, Lost, LostTransient, Duck] {
        assert!(collect(step(&mut state, Event::OsFocus(stray))).is_empty());
        assert_eq!(state.focus, pending);
    }
    assert_eq!(state.playback.status, MediaPlaybackStatus::Stopped);

    let denied = Event::FocusResult {
        attempt: 5,
        granted: false,
    };
    assert_eq!(
        collect(step(&mut state, denied)),
        vec![Effect::EmitAction(MediaAction::FocusLost)]
    );
    assert_eq!(state.focus, FocusState::Unfocused);
    assert_eq!(state.playback.status, MediaPlaybackStatus::Stopped);

    assert_eq!(
        collect(step(&mut state, Event::RequestDeferred(6))),
        vec![Effect::RequestDeferred(6)]
    );
    step(&mut state, publish(MediaPlaybackStatus::Playing, 3.0));
    let granted = Event::FocusResult {
        attempt: 6,
        granted: true,
    };
    assert_eq!(
        collect(step(&mut state, granted)),
        vec![
            Effect::EmitAction(MediaAction::FocusGained),
            Effect::SyncPlayback
        ]
    );
    assert_eq!(state.playback.status, MediaPlaybackStatus::Playing);
}

#[test]
fn transient_interruptions_resume_only_the_uninterrupted_intent() {
    use AudioFocusEvent::{BecomingNoisy, Duck, Gained, Lost, LostTransient};
    use MediaPlaybackStatus::{Paused, Playing, Stopped};

    struct Case {
        name: &'static str,
        start: MediaPlaybackStatus,
        events: Vec<Event>,
        plays: usize,
        pauses: usize,
        unducks: usize,
    }
    let case = |name, events, plays, pauses| Case {
        name,
        start: Playing,
        events,
        plays,
        pauses,
        unducks: 0,
    };
    let os = Event::OsFocus;
    let ack = || publish(Paused, 12.0);

    let cases = [
        case(
            "acknowledged pause",
            vec![os(LostTransient), ack(), os(Gained)],
            1,
            1,
        ),
        case(
            "gain twice",
            vec![os(LostTransient), ack(), os(Gained), os(Gained)],
            1,
            1,
        ),
        case(
            "duplicate loss, late position and delayed acknowledgement",
            vec![
                os(LostTransient),
                os(LostTransient),
                publish(Playing, 11.0),
                ack(),
                os(Gained),
            ],
            1,
            1,
        ),
        case(
            "headset pause during loss",
            vec![
                os(LostTransient),
                ack(),
                Event::OsAction(MediaAction::Pause),
                os(Gained),
            ],
            0,
            2,
        ),
        case(
            "app pause during loss",
            vec![os(LostTransient), Event::CancelResume, ack(), os(Gained)],
            0,
            1,
        ),
        Case {
            start: Paused,
            ..case("initially paused", vec![os(LostTransient), os(Gained)], 0, 0)
        },
        Case {
            unducks: 1,
            ..case(
                "loss while ducked",
                vec![os(Duck), os(LostTransient), ack(), os(Gained)],
                1,
                1,
            )
        },
        case(
            "noisy route during loss",
            vec![os(LostTransient), ack(), os(BecomingNoisy), os(Gained)],
            0,
            1,
        ),
        case(
            "stop published during loss",
            vec![os(LostTransient), publish(Stopped, 12.0), os(Gained)],
            0,
            1,
        ),
        case(
            "stop action during loss",
            vec![
                os(LostTransient),
                ack(),
                Event::OsAction(MediaAction::Stop),
                os(Gained),
            ],
            0,
            1,
        ),
        case(
            "permanent loss during loss",
            vec![os(LostTransient), ack(), os(Lost), os(Gained)],
            0,
            1,
        ),
        case(
            "abandoned for a replacement session",
            vec![os(LostTransient), ack(), Event::AbandonFocus, os(Gained)],
            0,
            1,
        ),
        case(
            "session stopped",
            vec![os(LostTransient), Event::StopSession, os(Gained)],
            0,
            1,
        ),
        case(
            "new request during loss",
            vec![
                os(LostTransient),
                ack(),
                Event::RequestDeferred(7),
                Event::FocusResult {
                    attempt: 7,
                    granted: true,
                },
                os(Gained),
            ],
            0,
            1,
        ),
    ];

    for case in cases {
        let mut state = State::default();
        step(&mut state, publish(case.start, 10.0));
        let effects: Vec<Effect> = case
            .events
            .into_iter()
            .flat_map(|event| step(&mut state, event))
            .collect();
        assert_eq!(
            emitted(&effects, &MediaAction::Play),
            case.plays,
            "{}: Play",
            case.name
        );
        assert_eq!(
            emitted(&effects, &MediaAction::Pause),
            case.pauses,
            "{}: Pause",
            case.name
        );
        assert_eq!(
            emitted(&effects, &MediaAction::FocusDuck(false)),
            case.unducks,
            "{}: unduck",
            case.name
        );
    }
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

#[test]
fn focus_is_granted_at_once_without_a_deferred_backend() {
    let controls = MediaControls::new("OpenAudible");
    assert!(!controls.has_focus());
    controls.request_focus();
    assert!(controls.has_focus());
    assert!(controls.take_actions().is_empty());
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
