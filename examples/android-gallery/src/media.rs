use hobel::{
    App, AppSpec, AudioOutput, AudioOutputSpec, AudioOutputState, Color, Cx, El, Recorder,
    RecorderState, SampleFormat, ScrollSpec, Tx, Waker, WindowSpec, col, el, row, text,
};
use hobel::native_surface::SurfaceFit;
use hobel::color::oklch;
use hobel::{Player, PlayerState, Thumbnails};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

const SAMPLE_RATE: u32 = 48_000;
const CLIP: &[u8] = include_bytes!("../assets/media-test.mp4");

#[derive(Default)]
struct Media {
    waker: Option<Waker>,
    fixture: Option<Receiver<Result<PathBuf, String>>>,
    clip: Option<Player>,
    thumbnails: Option<Thumbnails>,
    thumbnails_done: usize,
    recorder: Option<Recorder>,
    mic: Option<RecorderState>,
    tone: Tone,
    error: Option<String>,
}

#[derive(Default)]
enum Tone {
    #[default]
    Idle,
    Opening(Receiver<Result<AudioOutput, String>>),
    Playing(AudioOutput),
    Done,
    Failed(String),
}

pub(super) fn open() {
    hobel::open_window(WindowSpec::from_app("android-media", App::new(AppSpec {
        setup: Some(setup),
        poll: Some(|s, _, _| s.poll()),
        ..AppSpec::new("Android media", (430.0, 780.0), Media::default, view)
    })));
}

fn setup(state: &mut Media, waker: Waker) {
    state.waker = Some(waker.clone());
    state.fixture = Some(background(waker, || {
        let dir = hobel::dirs::AppDirs::new("dev.hobel.gallery")
            .map(|dirs| dirs.cache().to_owned())
            .unwrap_or_else(|| PathBuf::from("/data/data/dev.hobel.gallery/cache"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join("media-test.mp4");
        std::fs::write(&path, CLIP).map_err(|e| e.to_string())?;
        Ok(path)
    }));
}

fn background<T: Send + 'static>(wake: Waker, work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Receiver<Result<T, String>> {
    let (send, receive) = mpsc::channel();
    let failed = send.clone();
    if let Err(error) = hobel::task::spawn("hobel-media-gallery", move || {
        let _ = send.send(work());
        wake();
    }) {
        let _ = failed.send(Err(error.to_string()));
    }
    receive
}

fn result<T>(receiver: &Receiver<Result<T, String>>) -> Option<Result<T, String>> {
    match receiver.try_recv() {
        Ok(value) => Some(value),
        Err(mpsc::TryRecvError::Empty) => None,
        Err(mpsc::TryRecvError::Disconnected) => Some(Err("media task stopped".into())),
    }
}

impl Media {
    fn poll(&mut self) -> bool {
        let mut dirty = false;
        if let Some(value) = self.fixture.as_ref().and_then(result) {
            self.fixture = None;
            match value {
                Ok(path) => {
                    let clip = Player::file(&path);
                    let recorder = Recorder::to_file(path.with_file_name("media-record.m4a"));
                    if let Some(wake) = &self.waker {
                        recorder.set_waker(wake.clone());
                        self.thumbnails = Some(Thumbnails::request(path).at(0.75).max_size(144).waker(wake.clone()).start());
                    }
                    self.clip = Some(clip);
                    self.recorder = Some(recorder);
                }
                Err(error) => self.error = Some(error),
            }
            dirty = true;
        }
        let thumbnails_done = self.thumbnails.as_ref().map_or(0, Thumbnails::completed);
        if self.thumbnails_done != thumbnails_done {
            self.thumbnails_done = thumbnails_done;
            dirty = true;
        }
        if let Some(recorder) = &self.recorder {
            let mic = recorder.state();
            if self.mic.as_ref() != Some(&mic) {
                self.mic = Some(mic);
                dirty = true;
            }
        }
        let tone = match &self.tone {
            Tone::Opening(receiver) => result(receiver).map(|value| match value {
                Ok(output) => Tone::Playing(output),
                Err(error) => Tone::Failed(error),
            }),
            Tone::Playing(output) => match output.state() {
                AudioOutputState::Ended => Some(Tone::Done),
                AudioOutputState::DeviceLost(error) => Some(Tone::Failed(error)),
                _ => None,
            },
            _ => None,
        };
        if let Some(tone) = tone {
            self.tone = tone;
            dirty = true;
        }
        dirty
    }

    fn tone(&mut self) {
        if matches!(self.tone, Tone::Opening(_) | Tone::Playing(_)) { return; }
        let Some(wake) = &self.waker else { return };
        let wake = wake.clone();
        self.tone = Tone::Opening(background(wake.clone(), move || {
            let output = AudioOutput::open(AudioOutputSpec::new(SampleFormat::I16, SAMPLE_RATE, 1).waker(wake))
                .map_err(|e| e.to_string())?;
            let samples: Vec<i16> = (0..SAMPLE_RATE / 2).map(|i| {
                let t = f64::from(i) / f64::from(SAMPLE_RATE);
                let fade = (t.min(0.5 - t) * 100.0).clamp(0.0, 1.0);
                (6500.0 * fade * (std::f64::consts::TAU * 440.0 * t).sin()) as i16
            }).collect();
            output.push_i16(&samples).map_err(|e| e.to_string())?;
            output.play();
            output.finish();
            Ok(output)
        }));
    }
}

fn button(id: &'static str, label: &str, press: impl Fn(&mut Media, &mut Tx) + 'static) -> El {
    el().key(id).role("button").label(label).focusable(true).radius(8.0).fill(oklch(0.40, 0.11, 251.0)).padding(12.0)
        .on_press_tx(press).child(text(label).color(Color::WHITE))
}

fn view(state: &Media, cx: &mut Cx<Media>) -> El {
    let [top, right, bottom, left] = cx.safe_area();
    let ink = if cx.system_dark() { Color::WHITE } else { Color::BLACK };
    let page = if cx.system_dark() { oklch(0.22, 0.025, 251.0) } else { oklch(0.97, 0.012, 251.0) };
    let label = |s: &str| text(s).color(ink);
    let tone = match &state.tone {
        Tone::Idle => "A 440 Hz test tone plays for half a second.",
        Tone::Opening(_) => "Opening audio output…",
        Tone::Playing(_) => "Playing test tone…",
        Tone::Done => "Tone finished.",
        Tone::Failed(error) => error,
    };
    let mut body = col().w_full().gap(12.0).padding(18.0)
        .child(button("back", "Back to components", |_, tx| tx.close_window()))
        .child(label("Android media"))
        .child(button("tone", "Play test tone", |s, _| s.tone()))
        .child(label(tone));
    if let Some(recorder) = &state.recorder {
        let (caption, recording) = match &state.mic {
            Some(RecorderState::Starting) => ("Waiting for microphone access…", false),
            Some(RecorderState::Recording) => ("Recording microphone", true),
            Some(RecorderState::Stopped) => ("Recording saved", false),
            Some(RecorderState::Interrupted(error) | RecorderState::Failed(error)) => (error.as_str(), false),
            _ => ("Microphone idle", false),
        };
        body = body.child(button("microphone", if recording { "Stop recording" } else { "Record microphone" }, |s, _| {
            if let Some(recorder) = &s.recorder {
                if recorder.is_recording() { let _ = recorder.stop(); } else { recorder.start(); }
            }
        })).child(label(caption)).child(
            el().key("microphone-meter").size(220.0, 8.0).radius(4.0).fill(oklch(0.51, 0.04, 251.0))
                .child(el().size(220.0, 8.0).radius(4.0).fill(oklch(0.77, 0.15, 156.0))
                    .origin(0.0, 0.5).live_scale(&recorder.live_level())),
        );
    }
    if let Some(clip) = &state.clip {
        let caption = match clip.state() {
            PlayerState::Loading => "Opening sample video…".into(),
            PlayerState::Playing => "Playing sample video".into(),
            PlayerState::Ended => "Sample video finished".into(),
            PlayerState::Failed(error) => error,
            _ => "Sample video ready".into(),
        };
        body = body.child(label(&caption)).child(
            el().key("movie").w_full().h(180.0).radius(10.0).fill(Color::BLACK).video(clip, SurfaceFit::Fit),
        ).child(row().gap(8.0)
            .child(button("play-video", "Play / pause", |s, _| {
                if let Some(clip) = &s.clip { if clip.state() == PlayerState::Playing { clip.pause(); } else { clip.play(); } }
            }))
            .child(button("seek-video", "Seek to 1 s", |s, _| { if let Some(clip) = &s.clip { clip.seek(1.0); } })))
            .child(button("video-sound", if clip.muted() { "Unmute sample video" } else { "Mute sample video" }, |s, _| {
                if let Some(clip) = &s.clip { clip.set_muted(!clip.muted()); }
            }));
    }
    if let Some(frame) = state.thumbnails.as_ref().and_then(|strip| strip.frame(0)) {
        body = body.child(row().gap(10.0)
            .child(el().key("thumbnail").size(108.0, 64.0).radius(6.0).fill(Color::BLACK).pixels_fit(frame.pixels(), SurfaceFit::Fit))
            .child(label(frame.error().unwrap_or("Thumbnail · 0.75 s"))));
    }
    if let Some(error) = &state.error { body = body.child(label(error)); }
    col().w_full().h_full().pt(top).pr(right).pb(bottom).pl(left).fill(page)
        .child(col().key("media-scroll").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(body))
}
