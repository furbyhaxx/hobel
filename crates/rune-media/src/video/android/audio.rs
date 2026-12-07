use super::decode::{Track, Tracks, micros, seconds};
use crate::audio::{AudioOutput, AudioOutputSpec, AudioOutputState, SampleFormat};
use crate::media_ndk::{Codec, EOS, Extractor, Feed, Format, Output};
use crate::video::MediaSource;
use crate::video::rust_audio::TimeStretcher;
use std::time::Duration;

const AHEAD: Duration = Duration::from_millis(65);

#[derive(Clone, Copy)]
struct Pcm {
    hz: u32,
    channels: u16,
    format: SampleFormat,
}

impl Pcm {
    fn read(f: &Format) -> Result<Self, String> {
        let hz = f.int(c"sample-rate").and_then(|n| u32::try_from(n).ok()).filter(|n| (8000..=192000).contains(n));
        let channels = f.int(c"channel-count").and_then(|n| u16::try_from(n).ok()).filter(|n| (1..=8).contains(n));
        let (hz, channels) = hz.zip(channels).ok_or("Android audio decoder reported an invalid PCM format")?;
        let format = match f.int(c"pcm-encoding").unwrap_or(2) {
            2 => SampleFormat::I16,
            4 => SampleFormat::F32,
            n => return Err(format!("unsupported Android PCM encoding: {n}")),
        };
        Ok(Self { hz, channels, format })
    }
    fn frame_bytes(self) -> usize { usize::from(self.channels) * self.format.bytes_per_sample() }
}

pub(super) struct Sound {
    codec: Codec,
    extractor: Extractor,
    feed: Option<Feed>,
    pcm: Pcm,
    output: Option<AudioOutput>,
    stretcher: TimeStretcher,
    pcm_f32: Vec<f32>,
    stretched: Vec<f32>,
    sent: usize,
    rate: f32,
    from: f64,
    exhausted_at: Option<f64>,
    flushed: bool,
    tail: f64,
}

impl Sound {
    pub(super) fn from_source(source: &MediaSource, headers: &[(String, String)], at: f64, rate: f32) -> Result<Self, String> {
        let extractor = Extractor::open(source, headers)?;
        let track = Tracks::read(&extractor).audio.ok_or("no playable Android audio track")?;
        Self::open(extractor, track, at, rate)
    }

    pub(super) fn open(mut extractor: Extractor, track: Track, at: f64, rate: f32) -> Result<Self, String> {
        extractor.select(track.index)?;
        if at > 0.0 { extractor.seek(micros(at))?; }
        let pcm = Pcm::read(&track.format)?;
        let codec = Codec::buffer_decoder(&track.format)?;
        let stretcher = TimeStretcher::new(pcm.hz, pcm.channels, rate);
        Ok(Self {
            codec,
            extractor,
            feed: None,
            pcm,
            output: None,
            stretcher,
            pcm_f32: Vec::new(),
            stretched: Vec::new(),
            sent: 0,
            rate,
            from: at,
            exhausted_at: None,
            flushed: false,
            tail: at,
        })
    }

    pub(super) fn seek(&mut self, at: f64, rate: f32) -> Result<(), String> {
        self.output = None;
        self.extractor.seek(micros(at))?;
        if self.feed.take().is_some() {
            self.codec.flush()?;
        }
        self.pcm_f32.clear();
        self.stretched.clear();
        self.sent = 0;
        self.rate = rate;
        self.stretcher.set_rate(rate);
        self.stretcher.reset();
        self.from = at;
        self.exhausted_at = None;
        self.flushed = false;
        self.tail = at;
        Ok(())
    }

    pub(super) fn pause(&self) {
        if let Some(output) = &self.output { output.pause(); }
    }

    pub(super) fn end(&self) -> Option<f64> { self.exhausted_at }

    pub(super) fn pump(&mut self, volume: f32, muted: bool) -> Result<(), String> {
        if let Some(output) = &self.output {
            output.set_volume(volume);
            output.set_muted(muted);
            if let AudioOutputState::DeviceLost(reason) = output.state() { return Err(reason); }
            if matches!(output.state(), AudioOutputState::Paused) && self.exhausted_at.is_none() { output.play(); }
        }
        // Do not let codec startup, or skipping packets before a seek, stall video presentation.
        for _ in 0..8 {
            if self.sent < self.stretched.len() {
                let output = self.output.as_ref().ok_or("Android audio sink is missing")?;
                let position = output.position();
                let ahead = position.latency() + Duration::from_secs_f64(position.queued_frames() as f64 / f64::from(self.pcm.hz));
                if ahead >= AHEAD { break; }
                let ch = usize::from(self.pcm.channels).max(1);
                let accepted = output.push_f32(&self.stretched[self.sent..]).map_err(|e| e.to_string())?;
                self.sent += accepted * ch;
                if self.sent < self.stretched.len() { break; }
            }
            if self.exhausted_at.is_some() {
                if !self.flushed {
                    self.flushed = true;
                    self.sent = 0;
                    self.stretched.clear();
                    self.stretcher.flush(&mut self.stretched);
                    if !self.stretched.is_empty() {
                        continue;
                    }
                }
                if let Some(output) = self.output.as_ref().filter(|output| matches!(output.state(), AudioOutputState::Playing | AudioOutputState::Paused)) {
                    output.finish();
                }
                break;
            }
            if self.feed != Some(Feed::End) { self.feed = Some(self.extractor.feed(&mut self.codec)?); }
            match self.codec.output(0)? {
                Output::Waiting if self.feed == Some(Feed::Queued) => continue,
                Output::Waiting => break,
                Output::Format(format) => {
                    self.pcm = Pcm::read(&format)?;
                    self.stretcher = TimeStretcher::new(self.pcm.hz, self.pcm.channels, self.rate);
                    self.output = None;
                }
                Output::Buffer(buffer) => {
                    let pts = seconds(buffer.info.presentationTimeUs.max(0));
                    let source = buffer.bytes()?;
                    let frame_bytes = self.pcm.frame_bytes();
                    let frames = source.len() / frame_bytes;
                    let skip = (((self.from - pts) * f64::from(self.pcm.hz)).ceil().max(0.0) as usize).min(frames);
                    if skip < frames {
                        if self.output.is_none() {
                            let spec = AudioOutputSpec::new(SampleFormat::F32, self.pcm.hz, self.pcm.channels)
                                .buffer_duration(Duration::from_millis(100)).volume(volume).muted(muted);
                            let output = AudioOutput::open(spec).map_err(|e| e.to_string())?;
                            output.play();
                            self.output = Some(output);
                        }
                        self.sent = 0;
                        self.stretched.clear();
                        let slice = &source[skip * frame_bytes..frames * frame_bytes];
                        decode_to_f32(slice, self.pcm.format, &mut self.pcm_f32);
                        self.stretcher.process(&self.pcm_f32, &mut self.stretched);
                        self.tail = pts + frames as f64 / f64::from(self.pcm.hz);
                    }
                    if buffer.info.flags & EOS != 0 { self.exhausted_at = Some(self.tail); }
                }
            }
        }
        Ok(())
    }
}

fn decode_to_f32(bytes: &[u8], format: SampleFormat, out: &mut Vec<f32>) {
    out.clear();
    match format {
        SampleFormat::I16 => {
            out.reserve(bytes.len() / 2);
            for chunk in bytes.chunks_exact(2) {
                let s = i16::from_le_bytes([chunk[0], chunk[1]]);
                out.push(f32::from(s) / 32768.0);
            }
        }
        SampleFormat::F32 => {
            out.reserve(bytes.len() / 4);
            for chunk in bytes.chunks_exact(4) {
                out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
            }
        }
    }
}
