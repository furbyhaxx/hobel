//! Writes PCM WAV or uses Android's AAC encoder and MP4 muxer on the capture thread.

use super::{Options, RecordFormat, fake::wav_header};
use crate::media_ndk::{CODEC_WAIT_US, Codec, EOS, Feed, Format, Muxer, Output};
use hobel_core::time::{Instant, now};
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

const CODEC_PATIENCE: Duration = Duration::from_secs(2);

pub(super) enum Writer {
    Wav { file: BufWriter<File>, bytes: u32 },
    Aac { codec: Codec, muxer: Muxer },
}

fn io_error(e: std::io::Error) -> String { format!("could not write the recording: {e}") }

impl Writer {
    pub(super) fn open(path: &Path, opts: &Options) -> Result<Self, String> {
        match opts.format {
            RecordFormat::Wav => {
                let mut file = BufWriter::new(File::create(path).map_err(io_error)?);
                file.write_all(&wav_header(opts.sample_rate, opts.channels, 0)).map_err(io_error)?;
                Ok(Self::Wav { file, bytes: 0 })
            }
            RecordFormat::Aac => {
                let mut format = Format::new()?;
                format.set_text(c"mime", c"audio/mp4a-latm");
                format.set_int(c"sample-rate", opts.sample_rate as i32);
                format.set_int(c"channel-count", i32::from(opts.channels));
                format.set_int(c"aac-profile", 2); // AAC-LC
                format.set_int(c"bitrate", 96_000 * i32::from(opts.channels));
                let codec = Codec::encoder(&format)?;
                let muxer = Muxer::mp4(&File::create(path).map_err(io_error)?)?;
                Ok(Self::Aac { codec, muxer })
            }
        }
    }

    pub(super) fn write(&mut self, samples: &[i16], frames: u64, opts: &Options) -> Result<(), String> {
        match self {
            Self::Wav { file, bytes } => {
                let pcm = bytemuck::cast_slice(samples);
                let next = u32::try_from(pcm.len()).ok().and_then(|n| bytes.checked_add(n))
                    .filter(|n| *n <= u32::MAX - 36).ok_or("the recording is too long for a WAV file")?;
                file.write_all(pcm).map_err(io_error)?;
                *bytes = next;
                Ok(())
            }
            Self::Aac { codec, muxer } => {
                let mut pending = samples;
                let mut frames = frames;
                let mut expires = now() + CODEC_PATIENCE;
                while !pending.is_empty() {
                    let (feed, n) = codec.pcm(pending, opts.channels, micros(frames, opts.sample_rate), false)?;
                    if n > 0 {
                        pending = &pending[n..];
                        frames += (n / usize::from(opts.channels)) as u64;
                        expires = now() + CODEC_PATIENCE;
                    }
                    drain_one(codec, muxer, if feed == Feed::Waiting { CODEC_WAIT_US } else { 0 })?;
                    timely(expires)?;
                }
                Ok(())
            }
        }
    }

    pub(super) fn finish(self, frames: u64, opts: &Options) -> Result<(), String> {
        match self {
            Self::Wav { mut file, bytes } => {
                file.seek(SeekFrom::Start(0)).map_err(io_error)?;
                file.write_all(&wav_header(opts.sample_rate, opts.channels, bytes)).map_err(io_error)?;
                file.flush().map_err(io_error)
            }
            Self::Aac { mut codec, mut muxer } => {
                let expires = now() + CODEC_PATIENCE;
                while codec.pcm(&[], opts.channels, micros(frames, opts.sample_rate), true)?.0 == Feed::Waiting {
                    drain_one(&mut codec, &mut muxer, CODEC_WAIT_US)?;
                    timely(expires)?;
                }
                while !drain_one(&mut codec, &mut muxer, CODEC_WAIT_US)? { timely(expires)?; }
                muxer.finish()
            }
        }
    }
}

fn drain_one(codec: &mut Codec, muxer: &mut Muxer, wait: i64) -> Result<bool, String> {
    match codec.output(wait)? {
        Output::Waiting => Ok(false),
        Output::Format(format) => { muxer.start(&format)?; Ok(false) }
        Output::Buffer(buffer) => {
            muxer.write(&buffer)?;
            Ok(buffer.info.flags & EOS != 0)
        }
    }
}

fn micros(frames: u64, rate: u32) -> u64 { frames.saturating_mul(1_000_000) / u64::from(rate) }

fn timely(expires: Instant) -> Result<(), String> {
    if now() < expires { Ok(()) } else { Err("Android AAC encoder did not respond".into()) }
}
