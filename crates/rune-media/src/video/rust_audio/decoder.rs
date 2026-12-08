//! Pure-Rust audio demuxer and decoder built on `symphonia` (MP3, MP4/M4A/M4B/AAC, Ogg Vorbis,
//! FLAC, WAV/PCM, WebM/Matroska) and `opuscule` (Ogg/WebM Opus).

use super::http_source::HttpMediaSource;
use crate::video::{MediaSource, Meta};
use std::fs::File;
use std::io::ErrorKind;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{
    CodecParameters, Decoder as SymphoniaDecoder, DecoderOptions, CODEC_TYPE_AAC, CODEC_TYPE_NULL,
    CODEC_TYPE_OPUS,
};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource as SymphoniaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time, TimeBase};

/// Maximum consecutive packet decode errors before reporting a corrupted/unplayable stream
/// instead of spinning silently through the entire file.
const MAX_CONSECUTIVE_DECODE_ERRORS: u32 = 64;

/// Decoded PCM stream parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AudioFormat {
    pub sample_rate: u32,
    pub channels: u16,
}

/// A decoded audio packet: stream format and interleaved `f32` PCM.
pub(crate) struct DecodedPacket<'a> {
    pub format: AudioFormat,
    pub samples: &'a [f32],
}

/// An open, seekable pure-Rust audio decoder producing interleaved `f32` PCM.
pub(crate) struct AudioDecoder {
    reader: Box<dyn FormatReader>,
    track_id: u32,
    time_base: TimeBase,
    format: AudioFormat,
    duration: f64,
    decoder: InnerDecoder,
    /// Interleaved `f32` samples from the last decoded packet.
    pcm: Vec<f32>,
    /// Start timestamp in seconds of the current `pcm` buffer.
    pcm_pts: f64,
    /// When seeking accurately, drop decoded frames before this target timestamp.
    skip_until: Option<f64>,
    /// True once the demuxer reaches EOF.
    eof: bool,
    /// Consecutive packet decode errors since the last valid packet.
    consecutive_decode_errors: u32,
}

enum InnerDecoder {
    Symphonia {
        decoder: Box<dyn SymphoniaDecoder>,
        sample_buf: Option<SampleBuffer<f32>>,
    },
    Opus(Box<OpusDecoder>),
}

struct OpusDecoder {
    decoder: opuscule::Decoder,
    channels: usize,
    pre_skip: usize,
    skip_remaining: usize,
    gain: f32,
    scratch: Vec<f32>,
}

impl OpusDecoder {
    fn new(head: &[u8]) -> Result<Self, String> {
        if head.len() < 19 || &head[..8] != b"OpusHead" {
            return Err("Opus track without an OpusHead header".into());
        }
        let channels = head[9] as usize;
        if head[18] != 0 || !(1..=2).contains(&channels) {
            return Err(format!(
                "Opus with {channels} channels isn't supported (mono and stereo are)"
            ));
        }
        let pre_skip = u16::from_le_bytes([head[10], head[11]]) as usize;
        let gain_db = i16::from_le_bytes([head[16], head[17]]) as f32 / 256.0;
        let layout = if channels == 1 {
            opuscule::Channels::Mono
        } else {
            opuscule::Channels::Stereo
        };
        let decoder = opuscule::Decoder::new(opuscule::SampleRate::Hz48000, layout);
        // 120 ms at 48 kHz is the maximum Opus packet duration.
        let scratch = vec![0.0; 5760 * channels];
        Ok(Self {
            decoder,
            channels,
            pre_skip,
            skip_remaining: pre_skip,
            gain: 10f32.powf(gain_db / 20.0),
            scratch,
        })
    }

    fn reset(&mut self) {
        let layout = if self.channels == 1 {
            opuscule::Channels::Mono
        } else {
            opuscule::Channels::Stereo
        };
        self.decoder = opuscule::Decoder::new(opuscule::SampleRate::Hz48000, layout);
        self.skip_remaining = 0;
    }

    fn decode(&mut self, packet: &[u8], out: &mut Vec<f32>) -> Result<(), String> {
        out.clear();
        let frames = match self.decoder.decode(Some(packet), &mut self.scratch, false) {
            Ok(frames) => frames,
            Err(opuscule::Error::InvalidPacket) => return Ok(()),
            Err(e) => return Err(format!("Opus decode error: {e}")),
        };
        let start = self.skip_remaining.min(frames);
        self.skip_remaining -= start;
        let samples = &self.scratch[start * self.channels..frames * self.channels];
        let gain = self.gain;
        if (gain - 1.0).abs() < 1e-6 {
            out.extend_from_slice(samples);
        } else {
            out.extend(samples.iter().map(|&s| (s * gain).clamp(-1.0, 1.0)));
        }
        Ok(())
    }
}

/// Probes `source` and returns its [`Meta`] without keeping an open stream.
pub(crate) fn probe_meta(
    source: &MediaSource,
    headers: &[(String, String)],
) -> Result<Meta, String> {
    let decoder = AudioDecoder::open(source, headers)?;
    Ok(decoder.meta())
}

impl AudioDecoder {
    /// Opens `source` (local path, `file://` URL, or `http(s)://` URL with custom `headers`).
    pub(crate) fn open(source: &MediaSource, headers: &[(String, String)]) -> Result<Self, String> {
        let (stream, hint) = open_media_source(source, headers)?;
        let mss = MediaSourceStream::new(stream, Default::default());
        let format_opts = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let probed = symphonia::default::get_probe()
            .format(&hint, mss, &format_opts, &MetadataOptions::default())
            .map_err(|e| format!("can't open audio: {e}"))?;
        let reader = probed.format;

        let track = reader
            .tracks()
            .iter()
            .find(|t| is_supported_audio_track(t))
            .ok_or_else(|| "no playable audio track".to_owned())?;

        let track_id = track.id;
        let mut params = track.codec_params.clone();
        sanitize_aac_extra_data(&mut params);

        let (decoder, sample_rate, channels) = if params.codec == CODEC_TYPE_OPUS {
            let opus = OpusDecoder::new(params.extra_data.as_deref().unwrap_or_default())?;
            let ch = opus.channels as u16;
            (InnerDecoder::Opus(Box::new(opus)), 48_000, ch)
        } else {
            let dec = symphonia::default::get_codecs()
                .make(&params, &DecoderOptions::default())
                .map_err(|e| format!("unsupported audio codec: {e}"))?;
            let sr = params.sample_rate.unwrap_or(48_000);
            let ch = params
                .channels
                .map(|c| c.count() as u16)
                .filter(|&c| c > 0)
                .unwrap_or(2);
            (
                InnerDecoder::Symphonia {
                    decoder: dec,
                    sample_buf: None,
                },
                sr,
                ch,
            )
        };

        let time_base = params
            .time_base
            .unwrap_or_else(|| TimeBase::new(1, sample_rate.max(1)));

        let duration = estimate_duration(&params, time_base, &decoder);

        Ok(Self {
            reader,
            track_id,
            time_base,
            format: AudioFormat {
                sample_rate,
                channels,
            },
            duration,
            decoder,
            pcm: Vec::new(),
            pcm_pts: 0.0,
            skip_until: None,
            eof: false,
            consecutive_decode_errors: 0,
        })
    }

    pub(crate) fn format(&self) -> AudioFormat {
        self.format
    }

    pub(crate) fn duration(&self) -> f64 {
        self.duration
    }

    pub(crate) fn meta(&self) -> Meta {
        Meta {
            duration: self.duration,
            size: None,
            frame: None,
            sound: true,
        }
    }

    #[cfg(test)]
    pub(crate) fn is_eof(&self) -> bool {
        self.eof
    }

    /// Seeks to `seconds` (clamped to `[0, duration]` when duration is known).
    pub(crate) fn seek(&mut self, seconds: f64) -> Result<f64, String> {
        let target = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        let target = if self.duration > 0.0 {
            target.min(self.duration)
        } else {
            target
        };
        let secs = target.trunc() as u64;
        let frac = (target - target.trunc()).clamp(0.0, 0.999_999_999);
        let time = Time::new(secs, frac);
        let seek_to = SeekTo::Time {
            time,
            track_id: Some(self.track_id),
        };
        match self.reader.seek(SeekMode::Accurate, seek_to) {
            Ok(_) => {}
            Err(Error::SeekError(_)) => {
                // Fall back to coarse seek when the container lacks a fine seek index.
                self.reader
                    .seek(
                        SeekMode::Coarse,
                        SeekTo::Time {
                            time,
                            track_id: Some(self.track_id),
                        },
                    )
                    .ok();
            }
            Err(Error::ResetRequired) => {}
            Err(e) => return Err(format!("audio seek failed: {e}")),
        }
        match &mut self.decoder {
            InnerDecoder::Symphonia { decoder, .. } => decoder.reset(),
            InnerDecoder::Opus(opus) => opus.reset(),
        }
        self.pcm.clear();
        self.pcm_pts = target;
        self.skip_until = (target > 0.0).then_some(target);
        self.eof = false;
        self.consecutive_decode_errors = 0;
        Ok(target)
    }

    /// Decodes the next audio packet into interleaved `f32` PCM.
    /// Returns `Ok(Some(packet))` or `Ok(None)` at end of stream.
    pub(crate) fn next_packet(&mut self) -> Result<Option<DecodedPacket<'_>>, String> {
        if self.eof {
            return Ok(None);
        }
        loop {
            let packet = match self.reader.next_packet() {
                Ok(packet) => packet,
                Err(Error::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => {
                    self.eof = true;
                    return Ok(None);
                }
                Err(Error::ResetRequired) => {
                    if let InnerDecoder::Symphonia { decoder, .. } = &mut self.decoder {
                        decoder.reset();
                    }
                    continue;
                }
                Err(e) => return Err(format!("audio demux error: {e}")),
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            let ts = self.time_base.calc_time(packet.ts());
            let mut pts = ts.seconds as f64 + ts.frac;

            self.pcm.clear();
            match &mut self.decoder {
                InnerDecoder::Symphonia {
                    decoder,
                    sample_buf,
                } => match decoder.decode(&packet) {
                    Ok(audio) => {
                        self.consecutive_decode_errors = 0;
                        let spec = *audio.spec();
                        self.format.sample_rate = spec.rate;
                        self.format.channels = spec.channels.count() as u16;
                        let needed = audio.capacity() * spec.channels.count();
                        let buf = sample_buf.get_or_insert_with(|| {
                            SampleBuffer::new(audio.capacity() as u64, spec)
                        });
                        if buf.capacity() < needed {
                            *buf = SampleBuffer::new(audio.capacity() as u64, spec);
                        }
                        buf.copy_interleaved_ref(audio);
                        self.pcm.extend_from_slice(buf.samples());
                    }
                    Err(Error::DecodeError(msg)) => {
                        self.consecutive_decode_errors =
                            self.consecutive_decode_errors.saturating_add(1);
                        if self.consecutive_decode_errors >= MAX_CONSECUTIVE_DECODE_ERRORS {
                            return Err(format!(
                                "audio stream appears corrupted or encrypted ({msg})"
                            ));
                        }
                        continue;
                    }
                    Err(Error::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => {
                        self.eof = true;
                        return Ok(None);
                    }
                    Err(e) => return Err(format!("audio decode error: {e}")),
                },
                InnerDecoder::Opus(opus) => {
                    opus.decode(&packet.data, &mut self.pcm)?;
                }
            }

            if self.pcm.is_empty() {
                continue;
            }

            // Trim any pre-target frames decoded from a coarse/keyframe seek landing.
            if let Some(target) = self.skip_until {
                let ch = usize::from(self.format.channels).max(1);
                let frames = self.pcm.len() / ch;
                let sr = f64::from(self.format.sample_rate.max(1));
                let packet_end = pts + frames as f64 / sr;
                if packet_end <= target {
                    continue;
                }
                if pts < target {
                    let skip_frames = (((target - pts) * sr).floor() as usize).min(frames);
                    if skip_frames > 0 {
                        self.pcm.drain(..skip_frames * ch);
                        pts += skip_frames as f64 / sr;
                    }
                }
                self.skip_until = None;
            }

            if self.pcm.is_empty() {
                continue;
            }
            self.pcm_pts = pts;
            return Ok(Some(DecodedPacket {
                format: self.format,
                samples: &self.pcm,
            }));
        }
    }
}

/// Works around Symphonia 0.5's `M4AInfo::read` failing with `unexpected end of bitstream` on
/// valid 2-byte AAC-LC `AudioSpecificConfig`s (for example `0x12 0x12`, common in Audible/FFmpeg
/// `.m4b` audiobooks) whose 16th bit is `dependsOnCoreCoder = 0` and `extensionFlag = 1` or
/// `0x12 0x10` + trailing flag where Symphonia tries to read `extensionFlag3` past the 16-bit
/// buffer. When the 2-byte ASC is standard AAC-LC (`otype == 2`, `frameLengthFlag == 0`,
/// `dependsOnCoreCoder == 0`, `extensionFlag == 1`), clearing that trailing bit or padding a
/// zero byte (`extensionFlag3 = 0`) lets Symphonia parse the exact same AAC-LC stream cleanly.
pub(crate) fn sanitize_aac_extra_data(params: &mut CodecParameters) {
    if params.codec != CODEC_TYPE_AAC {
        return;
    }
    let Some(extra) = params.extra_data.as_mut() else {
        return;
    };
    if extra.len() != 2 {
        return;
    }
    // 2-byte AudioSpecificConfig bit layout (MSB-first):
    //   bits 0..5:   audioObjectType (2 = AAC-LC)
    //   bits 5..9:   samplingFrequencyIndex (0..14)
    //   bits 9..13:  channelConfiguration (1..7)
    //   bit  13:     frameLengthFlag (0 = 1024)
    //   bit  14:     dependsOnCoreCoder (0)
    //   bit  15:     extensionFlag (1 -> Symphonia tries to read bit 16 and hits EOF!)
    let otype = extra[0] >> 3;
    let freq_idx = ((extra[0] & 0x07) << 1) | (extra[1] >> 7);
    let ch_cfg = (extra[1] >> 3) & 0x0f;
    let ga_bits = extra[1] & 0x07;
    // Also handle `0x12 0x12` where `ga_bits == 0b010` (`dependsOnCoreCoder = 1`) or `0b001`
    // (`extensionFlag = 1`): some Audible/FFmpeg M4B encoders write a non-zero low nibble in
    // 2-byte AAC-LC extradata without appending extra config bytes, causing Symphonia 0.5's
    // `M4AInfo::read` to run past bit 16 and return `unexpected end of bitstream`.
    if otype == 2 && freq_idx < 15 && ch_cfg > 0 && ga_bits != 0 {
        extra[1] &= !0x07;
    }
}

fn is_supported_audio_track(track: &symphonia::core::formats::Track) -> bool {
    let params = &track.codec_params;
    if params.codec == CODEC_TYPE_NULL {
        return false;
    }
    if params.codec == CODEC_TYPE_OPUS {
        return true;
    }
    symphonia::default::get_codecs()
        .get_codec(params.codec)
        .is_some()
}

fn estimate_duration(
    params: &symphonia::core::codecs::CodecParameters,
    time_base: TimeBase,
    decoder: &InnerDecoder,
) -> f64 {
    if let Some(n_frames) = params.n_frames {
        // Ogg Opus reports `n_frames` in 48 kHz samples (`time_base == 1/48000`) including pre-skip
        // (RFC 7845 §4), whereas WebM/Matroska reports `n_frames` in container ticks (typically ms).
        let adjusted = match decoder {
            InnerDecoder::Opus(opus) if time_base.numer == 1 && time_base.denom == 48_000 => {
                n_frames.saturating_sub(opus.pre_skip as u64)
            }
            _ => n_frames,
        };
        let t = time_base.calc_time(adjusted);
        let secs = t.seconds as f64 + t.frac;
        if secs.is_finite() && secs >= 0.0 {
            return secs;
        }
    }
    0.0
}

fn open_media_source(
    source: &MediaSource,
    headers: &[(String, String)],
) -> Result<(Box<dyn SymphoniaSource>, Hint), String> {
    match source {
        MediaSource::File(path) => open_local_file(path),
        MediaSource::Url(url) => {
            if let Some(path) = url.strip_prefix("file://") {
                open_local_file(Path::new(path))
            } else if url.starts_with("http://") || url.starts_with("https://") {
                let http = HttpMediaSource::open(url, headers)?;
                let mut hint = Hint::new();
                if let Some(ext) = url_extension(url) {
                    hint.with_extension(&ext);
                }
                Ok((Box::new(http), hint))
            } else {
                Err(format!("unsupported audio URL scheme: {url}"))
            }
        }
    }
}

fn open_local_file(path: &Path) -> Result<(Box<dyn SymphoniaSource>, Hint), String> {
    let file = File::open(path).map_err(|e| format!("can't open {}: {e}", path.display()))?;
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    Ok((Box::new(file), hint))
}

fn url_extension(url: &str) -> Option<String> {
    let without_fragment = url.split('#').next().unwrap_or(url);
    let without_query = without_fragment
        .split('?')
        .next()
        .unwrap_or(without_fragment);
    let after_scheme = without_query
        .split_once("://")
        .map_or(without_query, |(_, rest)| rest);
    let (_, path) = after_scheme.split_once('/')?;
    let segment = path.rsplit('/').next()?;
    let (_, ext) = segment.rsplit_once('.')?;
    (!ext.is_empty()).then(|| ext.to_ascii_lowercase())
}
