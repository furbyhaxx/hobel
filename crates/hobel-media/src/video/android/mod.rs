//! NDK media decoding, with one worker per open player and an on-demand frame mailbox.

mod audio;
mod decode;
mod images;
mod yuv;

pub(super) use decode::open_thumbnails;

use super::rust_audio;
use super::{Kind, MediaSource, Meta, Pending, Seek, Shared, playback_enabled};
use crate::lock::lock;
use crate::media_ndk::Extractor;
use crate::native_surface::{ByteFrame, NativeSurface};
use audio::Sound;
use decode::{Picture, Reader, Still, Tracks};
use hobel_core::time::{self, Instant};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::Duration;

const AUDIO_TICK: Duration = Duration::from_millis(8);
const DURATION_TICK: Duration = Duration::from_millis(50);

#[derive(Default)]
pub(crate) struct Native {
    wake: Option<SyncSender<()>>,
    picture: Option<Picture>,
    still: Option<Still>,
}

pub(super) fn enable() {}

pub(super) fn created(shared: &Arc<Shared>) {
    if shared.kind == Kind::Video && !shared.headers.is_empty() {
        lock(&shared.ctl).fail("Android NDK media does not support custom request headers".into());
    } else if playback_enabled() && shared.kind == Kind::Audio {
        drive(shared);
    }
}

pub(super) fn probe(native: &mut Native, source: &MediaSource, headers: &[(String, String)], kind: Kind) -> Result<Meta, String> {
    if kind == Kind::Audio {
        return rust_audio::probe_meta(source, headers);
    }
    let extractor = Extractor::open(source, headers)?;
    let tracks = Tracks::read(&extractor);
    let meta = tracks.meta(kind)?;
    let track = tracks.video.ok_or("no playable Android video track")?;
    native.still = Some(Still::new(Reader::open(extractor, track)?, meta.duration));
    Ok(meta)
}

pub(super) fn decode(native: &mut Native, source: &MediaSource, headers: &[(String, String)], at: f64) -> Result<(ByteFrame, f64), String> {
    if native.still.is_none() { probe(native, source, headers, Kind::Video)?; }
    native.still.as_mut().ok_or("no playable Android video track")?.frame(at)
}

pub(super) fn apply(shared: &Arc<Shared>) {
    if !playback_enabled() { return; }
    if shared.kind == Kind::Audio {
        drive(shared);
    } else if let Some(wake) = &lock(&shared.native).wake {
        wake.try_send(()).ok();
    }
}

pub(super) fn preload(shared: &Arc<Shared>) { drive(shared); }

pub(super) fn drive(shared: &Arc<Shared>) {
    let mut native = lock(&shared.native);
    if let Some(wake) = &native.wake {
        wake.try_send(()).ok();
        return;
    }
    if lock(&shared.ctl).failed() { return; }
    if shared.kind == Kind::Audio {
        match rust_audio::spawn_worker(shared) {
            Ok(wake) => native.wake = Some(wake),
            Err(e) => {
                lock(&shared.ctl).fail(e);
                drop(native);
                shared.settle(true);
            }
        }
        return;
    }
    let (wake, changes) = mpsc::sync_channel(1);
    let weak = Arc::downgrade(shared);
    match thread::Builder::new().name("hobel-android-media".into()).spawn(move || run(&weak, &changes)) {
        Ok(_) => native.wake = Some(wake),
        Err(e) => {
            lock(&shared.ctl).fail(format!("could not start Android media worker: {e}"));
            drop(native);
            shared.settle(true);
        }
    }
}

pub(super) fn pull(shared: &Arc<Shared>, surface: &NativeSurface, _: Instant) -> bool {
    let started = lock(&shared.native).wake.is_some();
    if !started { drive(shared); }
    let mut native = lock(&shared.native);
    let mut ctl = lock(&shared.ctl);
    if let Some(picture) = native.picture.take().filter(|_| ctl.pending.is_none() && !ctl.failed()) {
        let id = ctl.next_frame_id();
        match surface.push_bytes(picture.bytes, id) {
            Ok(()) => {
                ctl.presented = Some(ctl.clamp_time(picture.pts));
                ctl.poster_seeking = None;
            }
            Err(error) => ctl.fail(error),
        }
    }
    false
}

pub(super) fn due(_: &Shared) -> Option<Instant> { None }
pub(super) fn live_time(_: &Shared, _: bool) -> Option<f64> { None }
pub(super) fn is_seeking(shared: &Shared) -> bool { lock(&shared.ctl).is_seeking() }
pub(super) fn presented_time(shared: &Shared) -> Option<f64> { lock(&shared.ctl).presented }

struct Movie {
    reader: Reader,
    ready: Option<Picture>,
    last: f64,
    exhausted: bool,
    sound: MovieSound,
}

#[derive(Default)]
#[allow(clippy::large_enum_variant, reason = "one per open movie, inside the boxed `Movie`")]
enum MovieSound {
    #[default]
    Idle,
    Playing(Sound),
    Unavailable,
}

#[allow(clippy::large_enum_variant, reason = "one per open player")]
enum Clip {
    Video(Box<Movie>),
    Audio(Sound),
}

impl Clip {
    fn open(source: &MediaSource, headers: &[(String, String)], kind: Kind) -> Result<(Self, Meta), String> {
        let extractor = Extractor::open(source, headers)?;
        let tracks = Tracks::read(&extractor);
        let meta = tracks.meta(kind)?;
        let clip = match kind {
            Kind::Video => {
                let track = tracks.video.ok_or("no playable Android video track")?;
                let reader = Reader::open(extractor, track)?;
                Self::Video(Box::new(Movie { reader, ready: None, last: 0.0, exhausted: false, sound: MovieSound::Idle }))
            }
            Kind::Audio => {
                let track = tracks.audio.ok_or("no playable Android audio track")?;
                Self::Audio(Sound::open(extractor, track, 0.0, 1.0)?)
            }
        };
        Ok((clip, meta))
    }
}

#[derive(Clone, Copy)]
enum Clock {
    Parked { at: f64, rate: f32 },
    Running { at: f64, since: Instant, rate: f32 },
}

impl Clock {
    fn position(self, now: Instant) -> f64 {
        match self {
            Self::Parked { at, .. } => at,
            Self::Running { at, since, rate } => at + now.saturating_duration_since(since).as_secs_f64() * f64::from(rate),
        }
    }
    fn rate(self) -> f32 {
        match self { Self::Parked { rate, .. } | Self::Running { rate, .. } => rate }
    }
    fn set(&mut self, now: Instant, playing: bool, seek: Option<f64>, rate: f32) {
        if seek.is_some() || self.rate() != rate || matches!(*self, Self::Running { .. }) != playing {
            let at = seek.unwrap_or_else(|| self.position(now));
            *self = if playing { Self::Running { at, since: now, rate } } else { Self::Parked { at, rate } };
        }
    }
}

#[derive(Clone, Copy)]
struct Intent {
    ask: Option<Seek>,
    play: bool,
    rate: f32,
    muted: bool,
    volume: f32,
}

fn intent(shared: &Shared, meta: Meta, first: bool) -> Option<Intent> {
    let mut ctl = lock(&shared.ctl);
    if ctl.failed() { return None; }
    let pending = ctl.pending.take();
    let ask = match pending {
        Some(Pending::Seek(seek)) => Some(Seek { at: ctl.clamp_time(seek.at), ..seek }),
        Some(Pending::Step(frames)) => meta.step_from(ctl.presented.unwrap_or(ctl.time), frames)
            .map(|(frame, _)| Seek::exact(meta.frame_time(frame))),
        None => None,
    }.or_else(|| first.then(|| Seek::exact(ctl.time)));
    if ask.is_some() && pending.is_some() {
        ctl.poster_seeking = Some(ctl.posters.next());
    }
    Some(Intent { ask, play: ctl.playing(), rate: ctl.rate, muted: ctl.muted, volume: ctl.volume })
}

struct Playback {
    clip: Clip,
    meta: Meta,
    clock: Clock,
    source: MediaSource,
    headers: Vec<(String, String)>,
}

struct Tick {
    frame: Option<Picture>,
    at: f64,
    at_end: bool,
    wait: Option<Duration>,
}

impl Playback {
    fn update(&mut self, intent: Intent) -> Result<Tick, String> {
        let Intent { ask, play, rate, muted, volume } = intent;
        let rate_changed = self.clock.rate() != rate;
        let now = time::now();
        let mut frame = None;
        let mut landed = None;
        if let Some(Seek { at, exact }) = ask {
            let actual = match &mut self.clip {
                Clip::Video(movie) => {
                    let picture = movie.reader.seek(at, exact, self.meta.duration)?;
                    let time = if exact { at } else { picture.pts };
                    movie.last = picture.pts;
                    movie.ready = None;
                    movie.exhausted = false;
                    movie.sound = MovieSound::Idle;
                    frame = Some(picture);
                    time
                }
                Clip::Audio(audio) => {
                    audio.seek(at, rate)?;
                    at
                }
            };
            landed = Some(actual);
        } else if rate_changed {
            let at = self.clock.position(now);
            match &mut self.clip {
                Clip::Audio(audio) => audio.seek(at, rate)?,
                Clip::Video(movie) => movie.sound = MovieSound::Idle,
            }
        }
        let now = time::now();
        self.clock.set(now, play, landed, rate);
        let at = self.clock.position(now);
        if !play {
            match &self.clip {
                Clip::Video(movie) => {
                    if let MovieSound::Playing(audio) = &movie.sound { audio.pause(); }
                }
                Clip::Audio(audio) => audio.pause(),
            }
            return Ok(Tick { frame, at, at_end: false, wait: None });
        }
        let mut wait = DURATION_TICK;
        let end = match &mut self.clip {
            Clip::Audio(audio) => {
                audio.pump(volume, muted)?;
                wait = AUDIO_TICK;
                audio.end().map(|end| end.max(self.meta.duration))
            }
            Clip::Video(movie) => {
                if muted { movie.sound = MovieSound::Idle; }
                if !muted && self.meta.sound && matches!(movie.sound, MovieSound::Idle) {
                    movie.sound = match Sound::from_source(&self.source, &self.headers, at, rate) {
                        Ok(sound) => MovieSound::Playing(sound),
                        Err(err) => {
                            eprintln!("hobel: Android video audio could not be opened: {err}");
                            MovieSound::Unavailable
                        }
                    };
                }
                if let MovieSound::Playing(audio) = &mut movie.sound {
                    if let Err(err) = audio.pump(volume, false) {
                        eprintln!("hobel: Android video audio stopped: {err}");
                        movie.sound = MovieSound::Unavailable;
                    } else {
                        wait = AUDIO_TICK;
                    }
                }
                if frame.is_none() && !movie.exhausted {
                    if movie.ready.is_none() { movie.ready = movie.reader.next()?; }
                    if let Some(next) = &movie.ready {
                        if next.pts <= at + 0.001 {
                            movie.last = next.pts;
                            frame = movie.ready.take();
                            wait = Duration::ZERO;
                        } else {
                            wait = wait.min(Duration::from_secs_f64((next.pts - at) / f64::from(rate)));
                        }
                    } else {
                        movie.exhausted = true;
                    }
                }
                movie.exhausted.then_some(self.meta.duration.max(movie.last + self.meta.frame_step()))
            }
        };
        let at_end = end.is_some_and(|end| at >= end);
        Ok(Tick { frame, at, at_end, wait: (!at_end).then_some(wait) })
    }
}

fn run(weak: &Weak<Shared>, changes: &Receiver<()>) {
    let Some(shared) = weak.upgrade() else { return };
    let (source, headers, kind) = (shared.source.clone(), shared.headers.clone(), shared.kind);
    drop(shared);
    let (clip, meta) = match Clip::open(&source, &headers, kind) {
        Ok(opened) => opened,
        Err(error) => return fail(weak, error),
    };
    let Some(shared) = weak.upgrade() else { return };
    lock(&shared.ctl).open(Ok(meta));
    shared.settle(true);
    drop(shared);
    let mut playback = Playback { clip, meta, clock: Clock::Parked { at: 0.0, rate: 1.0 }, source, headers };
    let mut first = true;
    loop {
        let Some(shared) = weak.upgrade() else { return };
        let Some(intent) = intent(&shared, meta, first) else { return };
        first = false;
        drop(shared);
        let tick = match playback.update(intent) {
            Ok(tick) => tick,
            Err(error) => return fail(weak, error),
        };
        let Some(shared) = weak.upgrade() else { return };
        let mut native = lock(&shared.native);
        let mut ctl = lock(&shared.ctl);
        if ctl.pending.is_some() { continue; }
        let has_frame = tick.frame.is_some();
        if has_frame { native.picture = tick.frame; }
        if kind == Kind::Audio || (intent.ask.is_some() && !has_frame) { ctl.poster_seeking = None; }
        let restart = ctl.observe(tick.at, tick.at_end);
        if restart { ctl.pending = Some(Pending::Seek(Seek::exact(0.0))); }
        drop(ctl);
        drop(native);
        shared.settle(true);
        if has_frame { shared.wake_windows(); }
        drop(shared);
        if restart { continue; }
        match tick.wait {
            Some(delay) => match changes.recv_timeout(delay) {
                Ok(()) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            },
            None => if changes.recv().is_err() { return; },
        }
    }
}

fn fail(weak: &Weak<Shared>, error: String) {
    if let Some(shared) = weak.upgrade() {
        lock(&shared.ctl).fail(error);
        shared.settle(true);
    }
}
