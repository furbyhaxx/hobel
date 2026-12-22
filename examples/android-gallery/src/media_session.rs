//! Media session page: a player that starts output only with audio focus, acknowledges system
//! pauses, and changes metadata without touching the playback clock.
//!
//! The player answers the system on its own thread. Android stops the UI loop while the app is
//! hidden, and a call or a headset button still has to pause playback then.

use hobel::color::oklch;
use hobel::time::{self, Instant};
use hobel::{
    App, AppSpec, AudioOutput, AudioOutputSpec, Color, Cx, El, MediaAction, MediaControls,
    MediaMetadata, MediaPlaybackStatus, SampleFormat, ScrollSpec, Tx, Waker, WindowSpec, col, el,
    row, text,
};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak, mpsc};
use std::time::Duration;

const SAMPLE_RATE: u32 = 48_000;
const BOOK_SECS: f64 = 600.0;
const LOG_LINES: usize = 8;
const COVERS: [&[u8]; 2] = [
    include_bytes!("../assets/cover-a.png"),
    include_bytes!("../assets/cover-b.png"),
];

/// What the user last asked for. The session decides when output may run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Intent {
    Stopped,
    AwaitingFocus,
    Playing,
    Paused,
}

struct Player {
    controls: MediaControls,
    /// Redraws the page after the player thread changed something.
    ui: Option<Waker>,
    /// Bumped to end the running tone thread.
    tone: Arc<AtomicU64>,
    ducked: Arc<AtomicBool>,
    intent: Intent,
    base_secs: f64,
    since: Option<Instant>,
    rate: f64,
    chapter: u32,
    cover: usize,
    long_skips: bool,
    log: Vec<String>,
    revision: u64,
}

struct Session {
    player: Arc<Mutex<Player>>,
    drawn: u64,
}

pub(crate) fn open() {
    hobel::open_window(WindowSpec::from_app(
        "media-session",
        App::new(AppSpec {
            setup: Some(|s: &mut Session, waker: Waker| s.player().ui = Some(waker)),
            poll: Some(|s, _, _| {
                let revision = s.player().revision;
                std::mem::replace(&mut s.drawn, revision) != revision
            }),
            ..AppSpec::new("Media session", (430.0, 780.0), Session::new, view)
        }),
    ));
}

impl Session {
    fn new() -> Self {
        let controls = MediaControls::new("Hobel Gallery");
        let (signal, actions) = mpsc::channel();
        controls.set_waker(Arc::new(move || {
            signal.send(()).ok();
        }));
        let player = Arc::new(Mutex::new(Player {
            controls,
            ui: None,
            tone: Arc::default(),
            ducked: Arc::default(),
            intent: Intent::Stopped,
            base_secs: 0.0,
            since: None,
            rate: 1.0,
            chapter: 1,
            cover: 0,
            long_skips: false,
            log: Vec::new(),
            revision: 0,
        }));
        lock(&player).publish_metadata();
        // The thread ends with the page: dropping the player drops the session and its waker.
        let weak: Weak<Mutex<Player>> = Arc::downgrade(&player);
        let served = hobel::task::serve("gallery-media-session", actions, move |()| {
            let Some(player) = weak.upgrade() else {
                return ControlFlow::Break(());
            };
            lock(&player).on_actions();
            ControlFlow::Continue(())
        });
        if let Err(error) = served {
            lock(&player).note(format!("session thread failed: {error}"));
        }
        Self { player, drawn: 0 }
    }

    fn player(&self) -> MutexGuard<'_, Player> {
        lock(&self.player)
    }
}

fn lock(player: &Mutex<Player>) -> MutexGuard<'_, Player> {
    player.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Drop for Player {
    fn drop(&mut self) {
        self.tone.fetch_add(1, Ordering::Relaxed);
        self.controls.stop();
    }
}

impl Player {
    fn position(&self) -> f64 {
        let played = self.since.map_or(0.0, |t| t.elapsed().as_secs_f64() * self.rate);
        (self.base_secs + played).min(BOOK_SECS)
    }

    fn note(&mut self, line: impl Into<String>) {
        let line = line.into();
        eprintln!("media-session: {line}");
        if self.log.len() == LOG_LINES {
            self.log.remove(0);
        }
        self.log.push(line);
        self.revision += 1;
    }

    /// Metadata alone: the system keeps extrapolating from the last published position.
    fn publish_metadata(&self) {
        self.controls.set_metadata(
            MediaMetadata::new(format!("Chapter {}", self.chapter))
                .artist("Hobel")
                .album("Focus test book")
                .duration(BOOK_SECS)
                .artwork_png(COVERS[self.cover]),
        );
    }

    /// Publishes the position. Call on transport changes only: start, pause, seek and rate.
    fn publish_playback(&mut self) {
        self.revision += 1;
        let status = match self.intent {
            Intent::Stopped => return,
            Intent::Playing => MediaPlaybackStatus::Playing,
            Intent::AwaitingFocus | Intent::Paused => MediaPlaybackStatus::Paused,
        };
        self.controls.set_playback(status, self.base_secs, self.rate);
    }

    fn play(&mut self) {
        if self.intent == Intent::Playing {
            return;
        }
        if !self.controls.has_focus() {
            self.intent = Intent::AwaitingFocus;
            self.controls.request_focus();
        }
        // Android answers later with FocusGained or FocusLost. Other systems grant at once.
        if self.controls.has_focus() {
            self.start();
        }
    }

    fn start(&mut self) {
        let token = self.tone.fetch_add(1, Ordering::Relaxed) + 1;
        let (live, ducked) = (Arc::clone(&self.tone), Arc::clone(&self.ducked));
        if let Err(error) = hobel::task::spawn("gallery-tone", move || tone(token, &live, &ducked))
        {
            self.note(format!("tone thread failed: {error}"));
        }
        self.since = Some(time::now());
        self.intent = Intent::Playing;
        self.publish_playback();
        self.note(format!("output started at {:.1} s", self.base_secs));
    }

    /// Stops output and publishes Paused. On its own this acknowledges a pause the system asked
    /// for, so playback resumes when a transient interruption ends.
    fn pause_output(&mut self) {
        self.base_secs = self.position();
        self.since = None;
        self.tone.fetch_add(1, Ordering::Relaxed);
        self.intent = Intent::Paused;
        self.publish_playback();
    }

    /// A pause the user asked for also cancels the resume after an interruption.
    fn user_pause(&mut self) {
        self.controls.cancel_resume();
        self.pause_output();
        self.note("paused by the user");
    }

    fn stop(&mut self) {
        self.tone.fetch_add(1, Ordering::Relaxed);
        self.base_secs = 0.0;
        self.since = None;
        self.intent = Intent::Stopped;
        self.controls.stop();
        self.revision += 1;
    }

    fn seek(&mut self, to: f64) {
        self.base_secs = to.clamp(0.0, BOOK_SECS);
        if self.since.is_some() {
            self.since = Some(time::now());
        }
        self.publish_playback();
    }

    /// Runs on the player thread whenever the session has actions.
    fn on_actions(&mut self) {
        for action in self.controls.take_actions() {
            self.note(format!("{action:?}"));
            match action {
                MediaAction::FocusGained if self.intent == Intent::AwaitingFocus => self.start(),
                MediaAction::FocusLost if self.intent == Intent::AwaitingFocus => {
                    self.intent = Intent::Paused;
                    self.note("focus denied, staying paused");
                }
                MediaAction::Play => self.play(),
                MediaAction::Pause if self.intent == Intent::Playing => self.pause_output(),
                MediaAction::Pause if self.intent == Intent::AwaitingFocus => {
                    self.intent = Intent::Paused;
                }
                MediaAction::TogglePlayPause if self.intent == Intent::Playing => self.user_pause(),
                MediaAction::TogglePlayPause => self.play(),
                MediaAction::Stop => self.stop(),
                MediaAction::SeekTo(to) => self.seek(to),
                MediaAction::SeekBy(by) => self.seek(self.position() + by),
                MediaAction::FocusDuck(on) => self.ducked.store(on, Ordering::Relaxed),
                _ => {}
            }
        }
        if let Some(ui) = &self.ui {
            ui();
        }
    }
}

/// Plays a 440 Hz tone until `live` moves past `token`.
fn tone(token: u64, live: &AtomicU64, ducked: &AtomicBool) {
    let spec = AudioOutputSpec::new(SampleFormat::I16, SAMPLE_RATE, 1)
        .buffer_duration(Duration::from_millis(500));
    let output = match AudioOutput::open(spec) {
        Ok(output) => output,
        Err(error) => {
            eprintln!("media-session: audio output failed: {error}");
            return;
        }
    };
    // 100 ms holds 44 whole cycles, so repeated chunks join without a click.
    let chunk: Vec<i16> = (0..SAMPLE_RATE / 10)
        .map(|i| {
            let t = f64::from(i) / f64::from(SAMPLE_RATE);
            (4000.0 * (std::f64::consts::TAU * 440.0 * t).sin()) as i16
        })
        .collect();
    output.play();
    while live.load(Ordering::Relaxed) == token {
        output.set_volume(if ducked.load(Ordering::Relaxed) { 0.2 } else { 1.0 });
        while output.has_capacity(chunk.len()) {
            if output.push_i16(&chunk).is_err() {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    output.pause();
}

fn button(id: &'static str, label: &str, press: impl Fn(&mut Player) + 'static) -> El {
    el().key(id)
        .role("button")
        .label(label)
        .focusable(true)
        .radius(8.0)
        .fill(oklch(0.40, 0.11, 251.0))
        .padding(12.0)
        .on_press_tx(move |s: &mut Session, _: &mut Tx| press(&mut s.player()))
        .child(text(label).color(Color::WHITE))
}

fn view(state: &Session, cx: &mut Cx<Session>) -> El {
    let [top, right, bottom, left] = cx.safe_area();
    let dark = cx.system_dark();
    let ink = if dark { Color::WHITE } else { Color::BLACK };
    let page = if dark { oklch(0.22, 0.025, 251.0) } else { oklch(0.97, 0.012, 251.0) };
    let label = |s: String| text(s).color(ink);
    let player = state.player();
    let skips = if player.long_skips { "10 s back, 45 s forward" } else { "15 s back, 30 s forward" };
    let mut body = col()
        .w_full()
        .gap(10.0)
        .padding(18.0)
        .child(
            el().key("back")
                .role("button")
                .label("Back to components")
                .focusable(true)
                .radius(8.0)
                .fill(oklch(0.40, 0.11, 251.0))
                .padding(12.0)
                .on_press_tx(|_: &mut Session, tx: &mut Tx| tx.close_window())
                .child(text("Back to components").color(Color::WHITE)),
        )
        .child(label("Media session".into()))
        .child(label(format!("Player: {:?}", player.intent)).key("session-intent"))
        .child(label(format!("Focus: {:?}", player.controls.focus_state())).key("session-focus"))
        .child(label(format!("Published: {:?}", player.controls.playback_status())))
        .child(label(format!("Position at last update: {:.1} s at {}x", player.position(), player.rate)))
        .child(label(format!("Chapter {}, cover {}, skips {skips}", player.chapter, player.cover + 1)))
        .child(
            row()
                .gap(8.0)
                .child(button("play", "Play", Player::play))
                .child(button("pause", "Pause", Player::user_pause))
                .child(button("stop", "Stop", Player::stop)),
        )
        .child(
            row()
                .gap(8.0)
                .child(button("seek-back", "Back 20 s", |p| p.seek(p.position() - 20.0)))
                .child(button("rate", "Rate 1x / 1.5x", |p| {
                    let at = p.position();
                    p.rate = if p.rate == 1.0 { 1.5 } else { 1.0 };
                    p.seek(at);
                })),
        )
        .child(
            row()
                .gap(8.0)
                .child(button("chapter", "Next chapter", |p| {
                    p.chapter += 1;
                    p.publish_metadata();
                }))
                .child(button("cover", "New artwork", |p| {
                    p.cover = (p.cover + 1) % COVERS.len();
                    p.publish_metadata();
                })),
        )
        .child(button("skips", "Change skip intervals", |p| {
            p.long_skips = !p.long_skips;
            let (back, forward) = if p.long_skips { (10.0, 45.0) } else { (15.0, 30.0) };
            p.controls.set_skip_intervals(back, forward);
        }));
    for (index, line) in player.log.iter().enumerate() {
        body = body.child(label(line.clone()).key(format!("session-log/{index}")));
    }
    col().w_full().h_full().pt(top).pr(right).pb(bottom).pl(left).fill(page).child(
        col()
            .key("session-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(body),
    )
}
