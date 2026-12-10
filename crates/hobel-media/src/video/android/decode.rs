use super::images::Images;
use crate::media_ndk::{CODEC_WAIT_US, Codec, EOS, Extractor, Feed, Format as MediaFormat, Output};
use crate::native_surface::{ByteFrame, ColorInfo, Format, Matrix, Orient, Transfer};
use crate::video::thumbnails::{DecodedFrame, ThumbnailPrecision};
use crate::video::{Kind, MediaSource, Meta, nv12};
use hobel_core::time;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(3);

pub(super) struct Track {
    pub(super) index: usize,
    pub(super) format: MediaFormat,
}

impl Track {
    fn duration(&self) -> f64 { seconds(self.format.long(c"durationUs").unwrap_or(0).max(0)) }
}

pub(super) struct Tracks {
    pub(super) video: Option<Track>,
    pub(super) audio: Option<Track>,
}

impl Tracks {
    pub(super) fn read(source: &Extractor) -> Self {
        let mut tracks = Self { video: None, audio: None };
        for (index, format) in source.tracks() {
            let mime = format.text(c"mime").map(std::ffi::CStr::to_bytes).unwrap_or_default();
            if mime.starts_with(b"video/") && tracks.video.is_none() {
                tracks.video = Some(Track { index, format });
            } else if mime.starts_with(b"audio/") && tracks.audio.is_none() {
                tracks.audio = Some(Track { index, format });
            }
        }
        tracks
    }

    pub(super) fn meta(&self, kind: Kind) -> Result<Meta, String> {
        match kind {
            Kind::Audio => {
                let audio = self.audio.as_ref().ok_or("no playable Android audio track")?;
                Ok(Meta { duration: audio.duration(), size: None, frame: None, sound: true })
            }
            Kind::Video => {
                let video = self.video.as_ref().ok_or("no playable Android video track")?;
                let (w, h) = dimensions(&video.format)?;
                let [w, h] = orientation(&video.format).upright([w as u32, h as u32]);
                let format = &video.format;
                let fps = format.float(c"frame-rate").map(f64::from).or_else(|| format.int(c"frame-rate").map(f64::from));
                let frame = fps.filter(|&fps| fps.is_finite() && fps > 0.0).map(f64::recip);
                let audio_duration = self.audio.as_ref().map_or(0.0, Track::duration);
                Ok(Meta { duration: video.duration().max(audio_duration), size: Some((w, h)), frame, sound: self.audio.is_some() })
            }
        }
    }
}

fn dimensions(f: &MediaFormat) -> Result<(i32, i32), String> {
    let width = f.int(c"width").filter(|x| (1..=8192).contains(x));
    let height = f.int(c"height").filter(|x| (1..=8192).contains(x));
    width.zip(height).ok_or_else(|| "Android video dimensions are out of range".into())
}

fn orientation(f: &MediaFormat) -> Orient {
    match f.int(c"rotation-degrees").unwrap_or(0).rem_euclid(360) {
        90 => Orient([0, 1, -1, 0]),
        180 => Orient([-1, 0, 0, -1]),
        270 => Orient([0, -1, 1, 0]),
        _ => Orient::UP,
    }
}

fn stream_color(f: &MediaFormat, fallback: (Format, ColorInfo)) -> (Format, ColorInfo) {
    let range = match f.int(c"color-range") {
        Some(1) => Format::Nv12Full,
        Some(2) => Format::Nv12Video,
        _ => fallback.0,
    };
    let matrix = match f.int(c"color-standard") {
        Some(1) => Matrix::Bt709,
        Some(2 | 4) => Matrix::Bt601,
        _ => fallback.1.matrix,
    };
    let transfer = match f.int(c"color-transfer") {
        Some(3) => Transfer::Bt709,
        _ => fallback.1.transfer,
    };
    (range, ColorInfo { matrix, transfer })
}

pub(super) struct Picture {
    pub(super) bytes: ByteFrame,
    pub(super) pts: f64,
}

pub(super) struct Reader {
    feed: Option<Feed>,
    codec: Codec,
    source: Extractor,
    images: Images,
    orient: Orient,
    color: (Format, ColorInfo),
    next: Option<Picture>,
    ended: bool,
}

impl Reader {
    pub(super) fn open(mut source: Extractor, mut track: Track) -> Result<Self, String> {
        let (width, height) = dimensions(&track.format)?;
        let orient = orientation(&track.format);
        track.format.set_int(c"rotation-degrees", 0);
        let matrix = if height <= 576 { Matrix::Bt601 } else { Matrix::Bt709 };
        let color = stream_color(&track.format, (Format::Nv12Video, ColorInfo { matrix, transfer: Transfer::Bt709 }));
        source.select(track.index)?;
        let images = Images::new(width, height)?;
        let codec = images.decode_surface(&track.format)?;
        Ok(Self { feed: None, codec, source, images, orient, color, next: None, ended: false })
    }

    pub(super) fn next(&mut self) -> Result<Option<Picture>, String> {
        if let Some(next) = self.next.take() { return Ok(Some(next)); }
        let mut expires = time::now() + PATIENCE;
        while !self.ended {
            if self.feed != Some(Feed::End) {
                let feed = self.source.feed(&mut self.codec)?;
                if feed != Feed::Waiting { expires = time::now() + PATIENCE; }
                self.feed = Some(feed);
            }
            match self.codec.output(CODEC_WAIT_US)? {
                Output::Waiting => {
                    if time::now() >= expires { return Err("Android video decoder did not respond".into()); }
                }
                Output::Format(format) => self.color = stream_color(&format, self.color),
                Output::Buffer(buffer) => {
                    self.ended = buffer.info.flags & EOS != 0;
                    if buffer.info.size == 0 { continue; }
                    let pts = seconds(buffer.info.presentationTimeUs.max(0));
                    buffer.render()?;
                    let bytes = self.images.frame(self.color.0, self.color.1, self.orient)?;
                    return Ok(Some(Picture { bytes, pts }));
                }
            }
        }
        Ok(None)
    }

    fn reposition(&mut self, at: f64) -> Result<(), String> {
        self.source.seek(micros(at))?;
        if self.feed.is_some() {
            self.codec.flush()?;
        }
        self.next = None;
        self.feed = None;
        self.ended = false;
        Ok(())
    }

    pub(super) fn seek(&mut self, at: f64, exact: bool, duration: f64) -> Result<Picture, String> {
        let target = if duration > 0.0 { at.min((duration - 1e-6).max(0.0)) } else { at };
        self.reposition(target)?;
        let mut current = match self.next()? {
            Some(frame) => frame,
            None if target > 0.0 => {
                self.reposition(0.0)?;
                self.next()?.ok_or("no decoded Android video frame")?
            }
            None => return Err("no decoded Android video frame".into()),
        };
        if exact && current.pts <= target {
            while let Some(next) = self.next()? {
                if next.pts > target + 1e-6 {
                    self.next = Some(next);
                    break;
                }
                current = next;
            }
        }
        Ok(current)
    }
}

pub(super) fn seconds(micros: i64) -> f64 { micros as f64 / 1_000_000.0 }
pub(super) fn micros(seconds: f64) -> i64 { (seconds * 1_000_000.0).round() as i64 }

pub(in crate::video) struct Still {
    reader: Reader,
    duration: f64,
}

impl Still {
    pub(super) fn new(reader: Reader, duration: f64) -> Self { Self { reader, duration } }

    pub(super) fn frame(&mut self, at: f64) -> Result<(ByteFrame, f64), String> {
        let Picture { bytes, pts } = self.reader.seek(at, true, self.duration)?;
        Ok((bytes, pts))
    }

    pub(in crate::video) fn thumbnail(&mut self, at: f64, max_size: u32, precision: ThumbnailPrecision) -> Result<DecodedFrame, String> {
        let Picture { bytes, pts } = self.reader.seek(at, precision == ThumbnailPrecision::Exact, self.duration)?;
        let (width, height, rgba) = nv12::byte_frame_to_rgba(&bytes, Orient::UP)?;
        let (target_w, target_h) = hobel_image::scaled_dimensions(width, height, max_size);
        let (width, height, rgba) = hobel_image::downsample_rgba(width, height, rgba, target_w, target_h).map_err(|e| e.to_string())?;
        Ok(DecodedFrame { width, height, rgba, actual_time: pts })
    }
}

pub(in crate::video) fn open_thumbnails(source: &MediaSource, headers: &[(String, String)]) -> Result<Still, String> {
    let extractor = Extractor::open(source, headers)?;
    let track = Tracks::read(&extractor).video.ok_or("no playable Android video track")?;
    let duration = track.duration();
    Ok(Still::new(Reader::open(extractor, track)?, duration))
}
