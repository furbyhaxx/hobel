//! Cross-platform OS media controls, lockscreen metadata, and background audio focus.
//!
//! [`MediaControls`] (aliased as [`MediaSession`]) bridges an app's playback state to the host
//! platform's media transport controls:
//!
//! - **Android:** `android.media.session.MediaSession`, `Notification.MediaStyle` foreground
//!   service (`FOREGROUND_SERVICE_MEDIA_PLAYBACK`), `AudioManager` focus requests, and
//!   `ACTION_AUDIO_BECOMING_NOISY` headphone-unplug detection via `dev.hobel.HobelMediaService`.
//! - **Linux Desktop:** MPRIS2 (`org.mpris.MediaPlayer2` and `org.mpris.MediaPlayer2.Player`)
//!   over D-Bus when the `dbus` feature is enabled.
//! - **Web (`wasm32`):** `navigator.mediaSession` metadata, playback state, position state, and
//!   action handlers.
//! - **Other platforms and headless/test runs:** pure local state machine with no OS side effects.

pub mod machine;
#[cfg(test)]
mod machine_tests;

#[cfg(target_os = "android")]
pub mod android;
#[cfg(all(target_os = "linux", feature = "dbus"))]
mod linux;
#[cfg(not(any(
    target_os = "android",
    all(target_os = "linux", feature = "dbus"),
    all(target_arch = "wasm32", feature = "web-video")
)))]
mod unsupported;
#[cfg(all(target_arch = "wasm32", feature = "web-video"))]
mod web;

#[cfg(target_os = "android")]
use android as backend;
#[cfg(all(target_os = "linux", feature = "dbus"))]
use linux as backend;
#[cfg(not(any(
    target_os = "android",
    all(target_os = "linux", feature = "dbus"),
    all(target_arch = "wasm32", feature = "web-video")
)))]
use unsupported as backend;
#[cfg(all(target_arch = "wasm32", feature = "web-video"))]
use web as backend;

use crate::lock::lock;
use crate::video::{WakerSlot, playback_enabled};
use machine::{Effect, Event, FocusState, State, step};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Track or chapter metadata published to OS media controls and lockscreens.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaMetadata {
    title: String,
    artist: Option<String>,
    album: Option<String>,
    duration: Option<f64>,
    artwork_url: Option<String>,
    artwork_png: Option<Vec<u8>>,
}

impl MediaMetadata {
    /// Creates metadata with the given track or chapter title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// Sets the track or chapter title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Sets the artist, author, or narrator name.
    pub fn artist(mut self, artist: impl Into<String>) -> Self {
        let artist = artist.into();
        self.artist = (!artist.is_empty()).then_some(artist);
        self
    }

    /// Sets the album or book title.
    pub fn album(mut self, album: impl Into<String>) -> Self {
        let album = album.into();
        self.album = (!album.is_empty()).then_some(album);
        self
    }

    /// Sets the media duration in seconds. Non-finite or negative values clear the duration.
    pub fn duration(mut self, seconds: f64) -> Self {
        self.duration = (seconds.is_finite() && seconds >= 0.0).then_some(seconds);
        self
    }

    /// Sets an artwork URL (used by Web `MediaMetadata.artwork` and MPRIS2 `mpris:artUrl`).
    pub fn artwork_url(mut self, url: impl Into<String>) -> Self {
        let url = url.into();
        self.artwork_url = (!url.is_empty()).then_some(url);
        self
    }

    /// Sets raw PNG/JPEG cover artwork bytes (decoded into an Android lockscreen/notification bitmap).
    pub fn artwork_png(mut self, bytes: impl Into<Vec<u8>>) -> Self {
        let bytes = bytes.into();
        self.artwork_png = (!bytes.is_empty()).then_some(bytes);
        self
    }

    /// Returns the track or chapter title.
    pub fn title_str(&self) -> &str {
        &self.title
    }

    /// Returns the artist, author, or narrator name, if set.
    pub fn artist_str(&self) -> Option<&str> {
        self.artist.as_deref()
    }

    /// Returns the album or book title, if set.
    pub fn album_str(&self) -> Option<&str> {
        self.album.as_deref()
    }

    /// Returns the duration in seconds, if known.
    pub fn duration_secs(&self) -> Option<f64> {
        self.duration
    }

    /// Returns the artwork URL, if set.
    pub fn artwork_url_str(&self) -> Option<&str> {
        self.artwork_url.as_deref()
    }

    /// Returns the raw artwork bytes, if set.
    pub fn artwork_png_bytes(&self) -> Option<&[u8]> {
        self.artwork_png.as_deref()
    }
}

/// Playback transport status reported to OS media controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MediaPlaybackStatus {
    /// No active playback; foreground media service is stopped.
    #[default]
    Stopped,
    /// Playback is paused; controls remain available on the lockscreen/shade.
    Paused,
    /// Audio is actively playing.
    Playing,
}

/// Audio focus or output-route event reported by the operating system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AudioFocusEvent {
    /// Audio focus was permanently lost (another media app took over).
    Lost,
    /// Audio focus was transiently lost (e.g. phone call or voice assistant).
    LostTransient,
    /// Audio focus requested ducking (temporarily lower playback volume).
    Duck,
    /// Full audio focus was gained or restored.
    Gained,
    /// Audio output is about to become noisy (e.g. headphones unplugged).
    BecomingNoisy,
}

/// Incoming transport or audio-focus command delivered from OS media controls.
#[derive(Clone, Debug, PartialEq)]
pub enum MediaAction {
    /// Start or resume playback.
    Play,
    /// Pause playback.
    Pause,
    /// Toggle between playing and paused.
    TogglePlayPause,
    /// Stop playback.
    Stop,
    /// Advance to the next track or chapter.
    Next,
    /// Return to the previous track or chapter.
    Previous,
    /// Seek to an absolute position in seconds.
    SeekTo(f64),
    /// Seek relative to the current position in seconds (negative = backward, positive = forward).
    SeekBy(f64),
    /// Permanent audio focus loss.
    FocusLost,
    /// Transient audio focus loss.
    FocusLostTransient,
    /// Duck (`true`) or unduck (`false`) output volume.
    FocusDuck(bool),
    /// Audio focus gained or restored.
    FocusGained,
    /// Audio output became noisy (headphones disconnected).
    BecomingNoisy,
}

pub(crate) struct Inner {
    app_name: String,
    state: Mutex<State>,
    actions: Mutex<VecDeque<MediaAction>>,
    generation: AtomicU64,
    waker: WakerSlot,
    native: Mutex<Option<backend::Native>>,
}

impl Inner {
    fn dispatch_effects(self: &Arc<Self>, effects: hobel_core::machine::Effects<Effect>) {
        let mut wake_gen = None;
        for effect in effects {
            match effect {
                Effect::SyncMetadata => {
                    let meta = lock(&self.state).metadata.clone();
                    if let Some(meta) = meta {
                        self.with_native(|native| native.set_metadata(&meta));
                    }
                }
                Effect::SyncPlayback => {
                    let snap = lock(&self.state).playback.clone();
                    self.with_native(|native| {
                        native.set_playback(snap.status, snap.position_secs, snap.rate);
                    });
                }
                Effect::SyncSkipIntervals => {
                    let (back, fwd) = {
                        let s = lock(&self.state);
                        (s.skip_backward_secs, s.skip_forward_secs)
                    };
                    self.with_native(|native| native.set_skip_intervals(back, fwd));
                }
                Effect::RequestDeferred(attempt) => {
                    #[cfg(target_os = "android")]
                    let submitted = {
                        let mut native = lock(&self.native);
                        if !matches!(lock(&self.state).focus, FocusState::Pending { attempt: id, .. } if id == attempt)
                        {
                            continue;
                        }
                        native
                            .as_mut()
                            .is_some_and(|native| native.request_deferred(attempt))
                    };
                    #[cfg(not(target_os = "android"))]
                    let submitted = false;
                    if !submitted {
                        self.focus_result(attempt, false);
                    }
                }
                Effect::RequestOsFocus => {
                    #[cfg(not(target_os = "android"))]
                    self.with_native(|native| native.request_focus());
                }
                Effect::AbandonOsFocus => {
                    self.with_native(|native| native.abandon_focus());
                }
                Effect::StopOsSession => {
                    self.with_native(|native| native.stop());
                }
                Effect::EmitAction(action) => {
                    lock(&self.actions).push_back(action);
                    let gen_id = self
                        .generation
                        .fetch_add(1, Ordering::AcqRel)
                        .wrapping_add(1);
                    wake_gen = Some(gen_id);
                }
            }
        }
        if let Some(gen_id) = wake_gen {
            self.waker.tell(gen_id);
        }
    }

    fn with_native(&self, f: impl FnOnce(&mut backend::Native)) {
        if let Some(native) = lock(&self.native).as_mut() {
            f(native);
        }
    }

    pub(crate) fn push_os_action(self: &Arc<Self>, action: MediaAction) {
        let effects = {
            let mut state = lock(&self.state);
            step(&mut state, Event::OsAction(action))
        };
        self.dispatch_effects(effects);
    }

    fn focus_result(self: &Arc<Self>, attempt: u32, granted: bool) {
        let effects = step(
            &mut lock(&self.state),
            Event::FocusResult { attempt, granted },
        );
        self.dispatch_effects(effects);
    }

    pub(crate) fn push_os_focus(self: &Arc<Self>, focus: AudioFocusEvent) {
        let effects = {
            let mut state = lock(&self.state);
            step(&mut state, Event::OsFocus(focus))
        };
        self.dispatch_effects(effects);
    }

    #[cfg_attr(
        not(all(target_arch = "wasm32", feature = "web-video")),
        allow(dead_code)
    )]
    pub(crate) fn skip_intervals(&self) -> (f64, f64) {
        let s = lock(&self.state);
        (s.skip_backward_secs, s.skip_forward_secs)
    }

    #[cfg_attr(not(all(target_os = "linux", feature = "dbus")), allow(dead_code))]
    pub(crate) fn app_name(&self) -> &str {
        &self.app_name
    }
}

/// Cross-platform OS media controls & background audio session handle.
///
/// Cheap to clone and thread-safe. In headless runs or tests (before a windowed event loop calls
/// `enable_playback`), `MediaControls` runs its pure state machine without touching OS services.
#[derive(Clone)]
pub struct MediaControls(Arc<Inner>);

/// Alias for [`MediaControls`].
pub type MediaSession = MediaControls;

impl std::fmt::Debug for MediaControls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = lock(&self.0.state).clone();
        f.debug_struct("MediaControls")
            .field("app_name", &self.0.app_name)
            .field("playback", &state.playback)
            .field("focus", &state.focus)
            .finish()
    }
}

impl MediaControls {
    /// Creates a new media session for `app_name`.
    ///
    /// On windowed platforms with a supported backend (Android, Linux with `dbus`, Web), attaches
    /// to the OS media controls. Under headless runs and tests, operates as a local no-op state
    /// machine.
    pub fn new(app_name: impl Into<String>) -> Self {
        let inner = Arc::new(Inner {
            app_name: app_name.into(),
            state: Mutex::new(State::default()),
            actions: Mutex::new(VecDeque::new()),
            generation: AtomicU64::new(0),
            waker: WakerSlot::default(),
            native: Mutex::new(None),
        });
        if playback_enabled() {
            let native = backend::Native::new(&inner);
            *lock(&inner.native) = native;
        }
        Self(inner)
    }

    /// Updates the metadata displayed on lockscreens, notification shades, and media trays.
    pub fn set_metadata(&self, metadata: MediaMetadata) {
        let effects = {
            let mut state = lock(&self.0.state);
            step(&mut state, Event::SetMetadata(metadata))
        };
        self.0.dispatch_effects(effects);
    }

    /// Updates playback status, current position in seconds, and playback rate (e.g. `1.0`, `1.5`).
    pub fn set_playback(&self, status: MediaPlaybackStatus, position_secs: f64, rate: f64) {
        let mut state = lock(&self.0.state);
        let request =
            if status == MediaPlaybackStatus::Playing && state.focus == FocusState::Unfocused {
                Self::deferred_request().map(|event| step(&mut state, event))
            } else {
                None
            };
        let effects = step(
            &mut state,
            Event::SetPlayback {
                status,
                position_secs,
                rate,
            },
        );
        drop(state);
        if let Some(request) = request {
            self.0.dispatch_effects(request);
        }
        self.0.dispatch_effects(effects);
    }

    /// Sets the backward and forward skip intervals in seconds (defaults: 15s back, 30s forward).
    pub fn set_skip_intervals(&self, backward_secs: f64, forward_secs: f64) {
        let effects = {
            let mut state = lock(&self.0.state);
            step(
                &mut state,
                Event::SetSkipIntervals {
                    backward_secs,
                    forward_secs,
                },
            )
        };
        self.0.dispatch_effects(effects);
    }

    /// Installs or replaces the waker notified when OS media actions arrive.
    ///
    /// A UI waker only runs while the app's UI loop does. Android stops that loop while the app
    /// is hidden, so a player that must answer in the background signals its own thread here.
    pub fn set_waker(&self, waker: hobel_core::Waker) {
        self.0.waker.set(waker);
        let gen_id = self.0.generation.load(Ordering::Acquire);
        if gen_id != 0 && !lock(&self.0.actions).is_empty() {
            self.0.waker.tell(gen_id);
        }
    }

    /// Drains all pending [`MediaAction`]s delivered since the last call.
    pub fn take_actions(&self) -> Vec<MediaAction> {
        lock(&self.0.actions).drain(..).collect()
    }

    fn deferred_request() -> Option<Event> {
        #[cfg(target_os = "android")]
        if playback_enabled() {
            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
            return Some(Event::RequestDeferred(NEXT.fetch_add(1, Ordering::Relaxed)));
        }
        None
    }

    /// True only when local output may start. Android reports its answer through
    /// `FocusGained` or `FocusLost`; other backends grant immediately.
    pub fn has_focus(&self) -> bool {
        matches!(self.focus_state(), FocusState::Focused | FocusState::Ducked)
    }

    /// Cancel automatic resume on a manual pause. Publishing Paused alone also
    /// acknowledges an OS interruption, so it preserves the original intent.
    pub fn cancel_resume(&self) {
        let effects = step(&mut lock(&self.0.state), Event::CancelResume);
        self.0.dispatch_effects(effects);
    }

    /// Requests OS audio focus explicitly.
    ///
    /// Android answers later: [`focus_state`](Self::focus_state) is `Pending` until
    /// `FocusGained` or `FocusLost` arrives through [`take_actions`](Self::take_actions), and a
    /// request made while one is pending is ignored. Other backends grant before this returns.
    pub fn request_focus(&self) {
        let effects = {
            let mut state = lock(&self.0.state);
            step(
                &mut state,
                Self::deferred_request().unwrap_or(Event::RequestFocus),
            )
        };
        self.0.dispatch_effects(effects);
    }

    /// Abandons OS audio focus explicitly.
    pub fn abandon_focus(&self) {
        let effects = {
            let mut state = lock(&self.0.state);
            step(&mut state, Event::AbandonFocus)
        };
        self.0.dispatch_effects(effects);
    }

    /// Stops the media session, abandoning audio focus and dismissing foreground controls.
    pub fn stop(&self) {
        let effects = {
            let mut state = lock(&self.0.state);
            step(&mut state, Event::StopSession)
        };
        self.0.dispatch_effects(effects);
    }

    /// Returns the current audio focus state tracked by the session machine.
    pub fn focus_state(&self) -> FocusState {
        lock(&self.0.state).focus
    }

    /// Returns the current playback status tracked by the session machine.
    pub fn playback_status(&self) -> MediaPlaybackStatus {
        lock(&self.0.state).playback.status
    }

    /// Injects an OS action into this session (for tests and custom platform bridges).
    pub fn dispatch_action(&self, action: MediaAction) {
        self.0.push_os_action(action);
    }

    /// Injects an audio focus event into this session (for tests and custom platform bridges).
    pub fn dispatch_focus(&self, focus: AudioFocusEvent) {
        self.0.push_os_focus(focus);
    }
}
