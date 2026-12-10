//! Linux desktop media controls via MPRIS2 (`org.mpris.MediaPlayer2` +
//! `org.mpris.MediaPlayer2.Player`) over the session D-Bus.
//!
//! Runs on a dedicated `async-io` background thread so the UI thread never blocks on D-Bus, and
//! degrades silently to a no-op when no session bus is reachable (e.g. headless CI/containers).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use async_channel::{Receiver, Sender, unbounded};
use futures_lite::FutureExt;
use zbus::fdo::{RequestNameFlags, RequestNameReply};
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, OwnedValue, Str, Value};
use zbus::{Connection, interface};

use crate::lock::lock;

use super::{Inner, MediaAction, MediaMetadata, MediaPlaybackStatus};

const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";
const TRACK_PATH: &str = "/dev/hobel/Track/0";
const SETUP_TIMEOUT: Duration = Duration::from_secs(2);

enum Command {
    Metadata(MediaMetadata),
    Playback { status: MediaPlaybackStatus, position_secs: f64, rate: f64 },
    Stop,
}

#[derive(Default)]
struct SharedState {
    identity: String,
    metadata: Option<MediaMetadata>,
    status: MediaPlaybackStatus,
    position_us: i64,
    rate: f64,
}

pub(super) struct Native {
    commands: Sender<Command>,
}

impl Native {
    pub(super) fn new(inner: &Arc<Inner>) -> Option<Self> {
        let bus_name = mpris_bus_name(inner.app_name(), std::process::id());
        let shared = Arc::new(Mutex::new(SharedState {
            identity: if inner.app_name().is_empty() {
                "Hobel".into()
            } else {
                inner.app_name().to_owned()
            },
            metadata: None,
            status: MediaPlaybackStatus::Stopped,
            position_us: 0,
            rate: 1.0,
        }));
        let (tx, rx) = unbounded();
        let weak = Arc::downgrade(inner);
        let spawned = std::thread::Builder::new()
            .name("hobel-mpris2".into())
            .spawn(move || async_io::block_on(serve(bus_name, shared, weak, rx)));
        spawned.ok()?;
        Some(Self { commands: tx })
    }

    pub(super) fn set_metadata(&mut self, meta: &MediaMetadata) {
        let _ = self.commands.try_send(Command::Metadata(meta.clone()));
    }

    pub(super) fn set_playback(&mut self, status: MediaPlaybackStatus, position_secs: f64, rate: f64) {
        let _ = self.commands.try_send(Command::Playback { status, position_secs, rate });
    }

    pub(super) fn set_skip_intervals(&mut self, _backward_secs: f64, _forward_secs: f64) {}

    pub(super) fn request_focus(&mut self) {}

    pub(super) fn abandon_focus(&mut self) {}

    pub(super) fn stop(&mut self) {
        let _ = self.commands.try_send(Command::Stop);
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        self.commands.close();
    }
}

/// Builds a valid MPRIS2 bus name: `org.mpris.MediaPlayer2.<sanitized>.instance<pid>`.
pub(crate) fn mpris_bus_name(app_name: &str, pid: u32) -> String {
    let mut slug = String::with_capacity(app_name.len());
    for ch in app_name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            slug.push(ch);
        } else if !slug.is_empty() && !slug.ends_with('_') {
            slug.push('_');
        }
    }
    let slug = slug.trim_matches('_');
    let head = if slug.is_empty() || slug.as_bytes()[0].is_ascii_digit() {
        format!("hobel_{slug}")
    } else {
        slug.to_owned()
    };
    format!("org.mpris.MediaPlayer2.{head}.instance{pid}")
}

struct RootIface {
    shared: Arc<Mutex<SharedState>>,
}

#[interface(name = "org.mpris.MediaPlayer2")]
impl RootIface {
    fn raise(&self) {}

    fn quit(&self) {}

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn identity(&self) -> String {
        lock(&self.shared).identity.clone()
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }
}

struct PlayerIface {
    shared: Arc<Mutex<SharedState>>,
    inner: Weak<Inner>,
}

impl PlayerIface {
    fn emit(&self, action: MediaAction) {
        if let Some(inner) = self.inner.upgrade() {
            inner.push_os_action(action);
        }
    }
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl PlayerIface {
    fn next(&self) {
        self.emit(MediaAction::Next);
    }

    fn previous(&self) {
        self.emit(MediaAction::Previous);
    }

    fn pause(&self) {
        self.emit(MediaAction::Pause);
    }

    fn play_pause(&self) {
        self.emit(MediaAction::TogglePlayPause);
    }

    fn stop(&self) {
        self.emit(MediaAction::Stop);
    }

    fn play(&self) {
        self.emit(MediaAction::Play);
    }

    fn seek(&self, offset_us: i64) {
        self.emit(MediaAction::SeekBy(offset_us as f64 / 1_000_000.0));
    }

    fn set_position(&self, _track_id: ObjectPath<'_>, position_us: i64) {
        self.emit(MediaAction::SeekTo((position_us.max(0)) as f64 / 1_000_000.0));
    }

    #[zbus(property)]
    fn playback_status(&self) -> &'static str {
        match lock(&self.shared).status {
            MediaPlaybackStatus::Playing => "Playing",
            MediaPlaybackStatus::Paused => "Paused",
            MediaPlaybackStatus::Stopped => "Stopped",
        }
    }

    #[zbus(property)]
    fn rate(&self) -> f64 {
        lock(&self.shared).rate
    }

    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        0.5
    }

    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        3.0
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        build_metadata(lock(&self.shared).metadata.as_ref())
    }

    #[zbus(property)]
    fn position(&self) -> i64 {
        lock(&self.shared).position_us
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }

    #[zbus(signal)]
    async fn seeked(emitter: &SignalEmitter<'_>, position_us: i64) -> zbus::Result<()>;
}

fn build_metadata(meta: Option<&MediaMetadata>) -> HashMap<String, OwnedValue> {
    let mut map = HashMap::new();
    if let Ok(path) = ObjectPath::try_from(TRACK_PATH) {
        if let Ok(val) = OwnedValue::try_from(Value::from(path)) {
            map.insert("mpris:trackid".into(), val);
        }
    }
    let Some(meta) = meta else { return map };
    map.insert("xesam:title".into(), OwnedValue::from(Str::from(meta.title_str().to_owned())));
    if let Some(artist) = meta.artist_str() {
        let artists = vec![artist.to_owned()];
        if let Ok(val) = OwnedValue::try_from(Value::from(artists)) {
            map.insert("xesam:artist".into(), val);
        }
    }
    if let Some(album) = meta.album_str() {
        map.insert("xesam:album".into(), OwnedValue::from(Str::from(album.to_owned())));
    }
    if let Some(duration) = meta.duration_secs() {
        let us = (duration * 1_000_000.0).round() as i64;
        map.insert("mpris:length".into(), OwnedValue::from(us.max(0)));
    }
    if let Some(url) = meta.artwork_url_str() {
        map.insert("mpris:artUrl".into(), OwnedValue::from(Str::from(url.to_owned())));
    }
    map
}

async fn timeout<T>(limit: Duration, future: impl std::future::Future<Output = T>) -> Option<T> {
    async { Some(future.await) }
        .or(async {
            async_io::Timer::after(limit).await;
            None
        })
        .await
}

async fn serve(
    bus_name: String,
    shared: Arc<Mutex<SharedState>>,
    inner: Weak<Inner>,
    commands: Receiver<Command>,
) {
    let root = RootIface { shared: Arc::clone(&shared) };
    let player = PlayerIface { shared: Arc::clone(&shared), inner };
    let setup = async {
        let conn = zbus::connection::Builder::session()?
            .serve_at(MPRIS_PATH, root)?
            .serve_at(MPRIS_PATH, player)?
            .build()
            .await?;
        let reply = conn
            .request_name_with_flags(bus_name.as_str(), RequestNameFlags::DoNotQueue.into())
            .await?;
        Ok::<(Connection, RequestNameReply), zbus::Error>((conn, reply))
    };
    let Some(Ok((conn, RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner))) =
        timeout(SETUP_TIMEOUT, setup).await
    else {
        return;
    };

    let Ok(iface_ref) = conn.object_server().interface::<_, PlayerIface>(MPRIS_PATH).await else {
        let _ = conn.release_name(bus_name.as_str()).await;
        let _ = conn.close().await;
        return;
    };

    while let Ok(cmd) = commands.recv().await {
        let emitter = iface_ref.signal_emitter();
        match cmd {
            Command::Metadata(meta) => {
                lock(&shared).metadata = Some(meta);
                let _ = iface_ref.get().await.metadata_changed(emitter).await;
            }
            Command::Playback { status, position_secs, rate } => {
                let pos_us = (position_secs * 1_000_000.0).round() as i64;
                let (status_changed, rate_changed, jumped) = {
                    let mut s = lock(&shared);
                    let sc = s.status != status;
                    let rc = (s.rate - rate).abs() > f64::EPSILON;
                    let jumped = (s.position_us - pos_us).abs() > 1_500_000;
                    s.status = status;
                    s.position_us = pos_us;
                    s.rate = rate;
                    (sc, rc, jumped)
                };
                let iface = iface_ref.get().await;
                if status_changed {
                    let _ = iface.playback_status_changed(emitter).await;
                }
                if rate_changed {
                    let _ = iface.rate_changed(emitter).await;
                }
                if jumped {
                    let _ = PlayerIface::seeked(emitter, pos_us).await;
                }
            }
            Command::Stop => {
                {
                    let mut s = lock(&shared);
                    s.status = MediaPlaybackStatus::Stopped;
                    s.position_us = 0;
                }
                let _ = iface_ref.get().await.playback_status_changed(emitter).await;
            }
        }
    }

    let _ = conn.release_name(bus_name.as_str()).await;
    let _ = conn.close().await;
}
