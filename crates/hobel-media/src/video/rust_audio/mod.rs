//! Shared pure-Rust audio playback backend (`symphonia` + `opuscule` + WSOLA time-stretcher)
//! feeding Hobel's [`AudioOutput`].
//!
//! Used by Linux (`Kind::Audio`) and Android (`Kind::Audio`), and exposes [`TimeStretcher`] so
//! Android video audio tracks also get pitch-preserving playback speed.

pub(crate) mod decoder;
pub(crate) mod http_source;
pub(crate) mod stretch;

pub(crate) use decoder::{probe_meta, AudioDecoder};
pub(crate) use stretch::TimeStretcher;

use crate::audio::{AudioOutput, AudioOutputSpec, AudioOutputState, AudioPushError, SampleFormat};
use crate::lock::lock;
use crate::video::{MediaSource, Meta, Pending, Seek, Shared};
use hobel_core::time::{self, Instant};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::Duration;

/// Polling cadence while playing audio so buffer refills stay well ahead of underruns.
const AUDIO_TICK: Duration = Duration::from_millis(8);
/// Target lead buffered in `AudioOutput` (ring + device latency).
/// Must exceed Bluetooth A2DP pipeline latency (~150-300 ms) plus the AAudio FIFO (~200 ms),
/// otherwise `ahead >= TARGET_AHEAD` stalls pushing and lets the device FIFO starve on A2DP.
const TARGET_AHEAD: Duration = Duration::from_millis(600);
/// Ring-buffer duration opened on `AudioOutput`.
const OUTPUT_BUFFER: Duration = Duration::from_millis(1_000);

/// Factory for opening an [`AudioOutput`] (real OS sink in production, `open_silent` in tests).
pub(crate) type OutputFactory = fn(AudioOutputSpec) -> Result<AudioOutput, String>;

fn open_default_output(spec: AudioOutputSpec) -> Result<AudioOutput, String> {
    AudioOutput::open(spec).map_err(|e| e.to_string())
}

/// Spawns a background worker thread driving a pure-Rust audio `Shared` clip.
pub(crate) fn spawn_worker(shared: &Arc<Shared>) -> Result<SyncSender<()>, String> {
    spawn_worker_with(shared, open_default_output)
}

pub(crate) fn spawn_worker_with(
    shared: &Arc<Shared>,
    open_output: OutputFactory,
) -> Result<SyncSender<()>, String> {
    let (wake, changes) = mpsc::sync_channel(1);
    let weak = Arc::downgrade(shared);
    thread::Builder::new()
        .name("hobel-rust-audio".into())
        .spawn(move || run_worker(&weak, &changes, open_output))
        .map_err(|e| format!("could not start audio worker: {e}"))?;
    Ok(wake)
}

/// Self-contained decode + WSOLA stretch + `AudioOutput` pump engine.
/// Driven either by [`run_worker`] or directly in deterministic unit tests.
pub(crate) struct AudioEngine {
    decoder: AudioDecoder,
    stretcher: TimeStretcher,
    output: Option<AudioOutput>,
    open_output: OutputFactory,
    /// Interleaved `f32` samples produced by `stretcher`, waiting to be pushed into `output`.
    pending: Vec<f32>,
    /// Number of `f32` samples already pushed from `pending`.
    sent: usize,
    /// Current playback rate.
    rate: f32,
    /// True once `decoder` reached EOF and `stretcher.flush` has been called.
    flushed: bool,
    /// True once `output.finish()` has been called for the current stream.
    finished: bool,
    /// Media time at the last seek/start/rate-change anchor.
    anchor_media: f64,
    /// Heard output duration (`AudioOutput::heard_duration`) at the last anchor.
    anchor_heard: Duration,
    /// Wall clock at the last anchor (used if `output` hasn't opened yet).
    anchor_wall: Instant,
    /// Current observed media position in seconds.
    position: f64,
    /// True when the clip has completely drained at end of stream.
    at_end: bool,
}

impl AudioEngine {
    pub(crate) fn open(
        source: &MediaSource,
        headers: &[(String, String)],
        open_output: OutputFactory,
    ) -> Result<(Self, Meta), String> {
        let decoder = AudioDecoder::open(source, headers)?;
        let meta = decoder.meta();
        let fmt = decoder.format();
        let stretcher = TimeStretcher::new(fmt.sample_rate, fmt.channels, 1.0);
        let engine = Self {
            decoder,
            stretcher,
            output: None,
            open_output,
            pending: Vec::new(),
            sent: 0,
            rate: 1.0,
            flushed: false,
            finished: false,
            anchor_media: 0.0,
            anchor_heard: Duration::ZERO,
            anchor_wall: time::now(),
            position: 0.0,
            at_end: false,
        };
        Ok((engine, meta))
    }

    pub(crate) fn position(&self) -> f64 {
        self.position
    }

    #[cfg(test)]
    pub(crate) fn at_end(&self) -> bool {
        self.at_end
    }

    pub(crate) fn seek(&mut self, seconds: f64) -> Result<(), String> {
        let landed = self.decoder.seek(seconds)?;
        self.stretcher.reset();
        self.pending.clear();
        self.sent = 0;
        self.flushed = false;
        self.finished = false;
        self.at_end = false;
        if let Some(output) = &self.output {
            output.flush();
        }
        self.anchor_media = landed;
        self.anchor_heard = Duration::ZERO;
        self.anchor_wall = time::now();
        self.position = landed;
        Ok(())
    }

    pub(crate) fn set_rate(&mut self, rate: f32) {
        let clamped = rate.clamp(stretch::MIN_RATE, stretch::MAX_RATE);
        if (self.rate - clamped).abs() < 1e-5 {
            return;
        }
        self.refresh_position();
        self.anchor_media = self.position;
        self.anchor_heard = self
            .output
            .as_ref()
            .map_or(Duration::ZERO, AudioOutput::heard_duration);
        self.anchor_wall = time::now();
        self.rate = clamped;
        self.stretcher.set_rate(clamped);
    }

    pub(crate) fn pause(&mut self) {
        self.refresh_position();
        if let Some(output) = &self.output {
            output.pause();
        }
    }

    /// Pumps decoded and time-stretched PCM into `AudioOutput`.
    /// Returns `Ok(true)` if playback reached end-of-stream and drained cleanly.
    pub(crate) fn pump(&mut self, volume: f32, muted: bool) -> Result<bool, String> {
        if let Some(output) = &self.output {
            output.set_volume(volume);
            output.set_muted(muted);
            match output.state() {
                AudioOutputState::DeviceLost(reason) => return Err(reason),
                AudioOutputState::Paused if !self.finished => output.play(),
                AudioOutputState::Ended if self.finished => {
                    self.refresh_position();
                    self.at_end = true;
                    return Ok(true);
                }
                _ => {}
            }
        }

        // Decode and push up to a bounded number of packets per tick.
        for _ in 0..16 {
            if self.sent < self.pending.len() {
                self.ensure_output(volume, muted)?;
                let Some(output) = self.output.as_ref() else {
                    return Err("audio output is not open".into());
                };
                let pos = output.position();
                let sr = f64::from(output.sample_rate().max(1));
                // Pace strictly by frames still queued in our ring buffer, NOT `pos.latency() +
                // queued`. High-latency sinks (Bluetooth A2DP reports 150-350 ms of hardware
                // latency) would otherwise satisfy `ahead >= TARGET_AHEAD` while the app ring is
                // completely empty, starving the device FIFO whenever A2DP drains a burst.
                let queued = Duration::from_secs_f64(pos.queued_frames() as f64 / sr);
                if queued >= TARGET_AHEAD {
                    break;
                }
                let ch = usize::from(output.channels()).max(1);
                match output.push_f32(&self.pending[self.sent..]) {
                    Ok(frames) => {
                        self.sent += frames * ch;
                        if frames == 0 || self.sent < self.pending.len() {
                            break;
                        }
                    }
                    Err(AudioPushError::Full) => break,
                    Err(AudioPushError::Draining) => break,
                    Err(e) => return Err(e.to_string()),
                }
            }

            if self.flushed {
                if !self.finished {
                    if let Some(output) = &self.output {
                        output.finish();
                        self.finished = true;
                    } else {
                        // Empty audio stream with zero decoded frames.
                        self.finished = true;
                        self.at_end = true;
                        return Ok(true);
                    }
                }
                break;
            }

            match self.decoder.next_packet()? {
                Some(packet) => {
                    let fmt = packet.format;
                    if self.stretcher.sample_rate() != fmt.sample_rate
                        || self.stretcher.channels() != fmt.channels
                    {
                        self.stretcher =
                            TimeStretcher::new(fmt.sample_rate, fmt.channels, self.rate);
                        self.output = None;
                    }
                    self.pending.clear();
                    self.sent = 0;
                    self.stretcher.process(packet.samples, &mut self.pending);
                }
                None => {
                    self.pending.clear();
                    self.sent = 0;
                    self.stretcher.flush(&mut self.pending);
                    self.flushed = true;
                }
            }
        }

        self.refresh_position();
        if self.finished {
            let ended = self
                .output
                .as_ref()
                .is_none_or(|o| matches!(o.state(), AudioOutputState::Ended));
            if ended {
                self.at_end = true;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn ensure_output(&mut self, volume: f32, muted: bool) -> Result<(), String> {
        if self.output.is_none() {
            let fmt = self.decoder.format();
            let spec = AudioOutputSpec::new(SampleFormat::F32, fmt.sample_rate, fmt.channels)
                .buffer_duration(OUTPUT_BUFFER)
                .volume(volume)
                .muted(muted)
                .app_name("Hobel")
                .stream_name("Audio");
            let output = (self.open_output)(spec)?;
            output.play();
            self.anchor_heard = output.heard_duration();
            self.anchor_wall = time::now();
            self.output = Some(output);
        }
        Ok(())
    }

    fn refresh_position(&mut self) {
        let elapsed = if let Some(output) = &self.output {
            output
                .heard_duration()
                .saturating_sub(self.anchor_heard)
                .as_secs_f64()
        } else {
            0.0
        };
        let mut pos = self.anchor_media + elapsed * f64::from(self.rate);
        let dur = self.decoder.duration();
        if dur > 0.0 {
            pos = pos.min(dur);
        }
        self.position = pos.max(0.0);
    }
}

#[derive(Clone, Copy)]
struct Intent {
    seek: Option<f64>,
    play: bool,
    rate: f32,
    muted: bool,
    volume: f32,
}

fn read_intent(shared: &Shared, first: bool) -> Option<Intent> {
    let mut ctl = lock(&shared.ctl);
    if ctl.failed() {
        return None;
    }
    let pending = ctl.pending.take();
    let seek = match pending {
        Some(Pending::Seek(seek)) => Some(ctl.clamp_time(seek.at)),
        Some(Pending::Step(_)) | None => None,
    }
    .or_else(|| (first && ctl.time > 0.0).then_some(ctl.time));
    if seek.is_some() && pending.is_some() {
        ctl.poster_seeking = Some(ctl.posters.next());
    }
    Some(Intent {
        seek,
        play: ctl.playing(),
        rate: ctl.rate,
        muted: ctl.muted,
        volume: ctl.volume,
    })
}

fn run_worker(weak: &Weak<Shared>, changes: &Receiver<()>, open_output: OutputFactory) {
    let Some(shared) = weak.upgrade() else { return };
    let (source, headers) = (shared.source.clone(), shared.headers.clone());
    drop(shared);

    let (mut engine, meta) = match AudioEngine::open(&source, &headers, open_output) {
        Ok(opened) => opened,
        Err(error) => return fail(weak, error),
    };

    let Some(shared) = weak.upgrade() else { return };
    lock(&shared.ctl).open(Ok(meta));
    shared.settle(true);
    drop(shared);

    let mut first = true;
    loop {
        let Some(shared) = weak.upgrade() else { return };
        let Some(intent) = read_intent(&shared, first) else {
            return;
        };
        first = false;
        drop(shared);

        if let Some(target) = intent.seek
            && let Err(err) = engine.seek(target)
        {
            return fail(weak, err);
        }
        engine.set_rate(intent.rate);

        let (at_end, wait) = if intent.play {
            match engine.pump(intent.volume, intent.muted) {
                Ok(ended) => (ended, (!ended).then_some(AUDIO_TICK)),
                Err(err) => return fail(weak, err),
            }
        } else {
            engine.pause();
            (false, None)
        };

        let at = engine.position();
        let Some(shared) = weak.upgrade() else { return };
        let mut ctl = lock(&shared.ctl);
        if ctl.pending.is_some() {
            continue;
        }
        ctl.poster_seeking = None;
        let restart = ctl.observe(at, at_end);
        if restart {
            ctl.pending = Some(Pending::Seek(Seek::exact(0.0)));
        }
        drop(ctl);
        shared.settle(true);
        drop(shared);

        if restart {
            continue;
        }
        match wait {
            Some(delay) => match changes.recv_timeout(delay) {
                Ok(()) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            },
            None => {
                if changes.recv().is_err() {
                    return;
                }
            }
        }
    }
}

fn fail(weak: &Weak<Shared>, error: String) {
    eprintln!("hobel-media: audio playback failed: {error}");
    if let Some(shared) = weak.upgrade() {
        lock(&shared.ctl).fail(error);
        shared.settle(true);
    }
}

#[cfg(test)]
mod http_source_tests;
#[cfg(test)]
mod player_tests;
#[cfg(test)]
mod stretch_tests;
