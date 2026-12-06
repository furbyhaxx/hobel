//! Owning wrappers for the Android NDK's synchronous media codec and extractor APIs.

#![allow(unsafe_code)]

use crate::MediaSource;
use ndk_sys::*;
use std::ffi::{CStr, CString};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::ptr::{self, NonNull};

pub(crate) const CODEC_WAIT_US: i64 = 10_000;
pub(crate) const EOS: u32 = AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM;

pub(crate) fn status(op: &str, result: media_status_t) -> Result<(), String> {
    if result == media_status_t::AMEDIA_OK { Ok(()) } else { Err(format!("{op}: Android media status {}", result.0)) }
}

pub(crate) struct Format(NonNull<AMediaFormat>);

impl Format {
    pub(crate) fn new() -> Result<Self, String> {
        // SAFETY: A successful allocation returns a new format owned by the caller.
        Self::owned(unsafe { AMediaFormat_new() })
    }

    fn owned(format: *mut AMediaFormat) -> Result<Self, String> {
        NonNull::new(format).map(Self).ok_or_else(|| "Android did not return a media format".into())
    }

    pub(crate) fn int(&self, key: &CStr) -> Option<i32> {
        let mut n = 0;
        // SAFETY: The format is live; the key is NUL-terminated and n is writable.
        unsafe { AMediaFormat_getInt32(self.0.as_ptr(), key.as_ptr(), &mut n) }.then_some(n)
    }

    pub(crate) fn long(&self, key: &CStr) -> Option<i64> {
        let mut n = 0;
        // SAFETY: The format is live; the key is NUL-terminated and n is writable.
        unsafe { AMediaFormat_getInt64(self.0.as_ptr(), key.as_ptr(), &mut n) }.then_some(n)
    }

    pub(crate) fn float(&self, key: &CStr) -> Option<f32> {
        let mut n = 0.0;
        // SAFETY: The format is live; the key is NUL-terminated and n is writable.
        unsafe { AMediaFormat_getFloat(self.0.as_ptr(), key.as_ptr(), &mut n) }.then_some(n)
    }

    pub(crate) fn text(&self, key: &CStr) -> Option<&CStr> {
        let mut text = ptr::null();
        // SAFETY: The format is live and the returned NUL-terminated text is borrowed from it.
        unsafe {
            (AMediaFormat_getString(self.0.as_ptr(), key.as_ptr(), &mut text) && !text.is_null())
                .then(|| CStr::from_ptr(text))
        }
    }

    pub(crate) fn set_int(&mut self, key: &CStr, n: i32) {
        // SAFETY: Exclusive access to the live format and a NUL-terminated key.
        unsafe { AMediaFormat_setInt32(self.0.as_ptr(), key.as_ptr(), n) };
    }

    pub(crate) fn set_text(&mut self, key: &CStr, text: &CStr) {
        // SAFETY: NDK copies the NUL-terminated key and value into the live format.
        unsafe { AMediaFormat_setString(self.0.as_ptr(), key.as_ptr(), text.as_ptr()) };
    }
}

impl Drop for Format {
    fn drop(&mut self) {
        // SAFETY: The format was returned as owned and is no longer borrowed.
        unsafe { AMediaFormat_delete(self.0.as_ptr()) };
    }
}

pub(crate) struct Extractor(NonNull<AMediaExtractor>);

// SAFETY: The synchronous extractor is exclusively owned and keeps no thread-local borrows.
unsafe impl Send for Extractor {}

impl Extractor {
    pub(crate) fn open(source: &MediaSource, headers: &[(String, String)]) -> Result<Self, String> {
        if !headers.is_empty() { return Err("Android NDK media does not support custom request headers".into()); }
        // SAFETY: A non-null extractor returned by new is owned by the caller.
        let raw = unsafe { AMediaExtractor_new() };
        let extractor = Self(NonNull::new(raw).ok_or("could not create an Android media extractor")?);
        match source {
            MediaSource::File(path) => extractor.file(path)?,
            MediaSource::Url(url) => {
                if !url.starts_with("https://") && !url.starts_with("http://") && !url.starts_with("file://") {
                    return Err("Android media expects a local file or an HTTP(S) URL".into());
                }
                let url = CString::new(url.as_bytes()).map_err(|_| "media URL contains a NUL byte")?;
                // SAFETY: The extractor is fresh; the NDK takes its own copy of the URL.
                status("opening Android media URL", unsafe { AMediaExtractor_setDataSource(raw, url.as_ptr()) })?;
            }
        }
        Ok(extractor)
    }

    fn file(&self, path: &Path) -> Result<(), String> {
        let file = File::open(path).map_err(|e| format!("could not open media file: {e}"))?;
        let meta = file.metadata().map_err(|e| format!("could not inspect media file: {e}"))?;
        if !meta.is_file() { return Err("media source is not a regular file".into()); }
        let bytes = i64::try_from(meta.len()).map_err(|_| "media file is too large")?;
        // SAFETY: The fd stays live through the call; the extractor duplicates it on success.
        status("opening Android media file", unsafe { AMediaExtractor_setDataSourceFd(self.0.as_ptr(), file.as_raw_fd(), 0, bytes) })
    }

    pub(crate) fn tracks(&self) -> impl Iterator<Item = (usize, Format)> + '_ {
        // SAFETY: Access to the track list of a live extractor with a data source.
        let count = unsafe { AMediaExtractor_getTrackCount(self.0.as_ptr()) };
        (0..count).filter_map(|i| {
            // SAFETY: The index was checked against track count and the returned format is owned.
            Format::owned(unsafe { AMediaExtractor_getTrackFormat(self.0.as_ptr(), i) }).ok().map(|f| (i, f))
        })
    }

    pub(crate) fn select(&mut self, index: usize) -> Result<(), String> {
        // SAFETY: The extractor is live. The NDK validates the track index.
        status("selecting Android media track", unsafe { AMediaExtractor_selectTrack(self.0.as_ptr(), index) })
    }

    pub(crate) fn seek(&mut self, time_us: i64) -> Result<(), String> {
        // SAFETY: An initialized extractor tolerates sample-accurate seek targets throughout the clip.
        status("seeking Android media", unsafe { AMediaExtractor_seekTo(self.0.as_ptr(), time_us, SeekMode::AMEDIAEXTRACTOR_SEEK_PREVIOUS_SYNC) })
    }

    pub(crate) fn feed(&mut self, codec: &mut Codec) -> Result<Feed, String> {
        codec.input(0, |buffer, capacity| {
            // SAFETY: The extractor is live and the codec's buffer is writable for its full capacity.
            unsafe {
                let raw = self.0.as_ptr();
                let time = AMediaExtractor_getSampleTime(raw);
                if time < 0 { return Ok((0, 0, EOS)); }
                let count = AMediaExtractor_readSampleData(raw, buffer, capacity);
                let count = usize::try_from(count).map_err(|_| "Android could not read a selected media sample")?;
                if count > capacity { return Err("Android media sample is larger than the decoder input buffer".into()); }
                AMediaExtractor_advance(raw);
                Ok((count, time as u64, 0))
            }
        })
    }
}

impl Drop for Extractor {
    fn drop(&mut self) {
        // SAFETY: The extractor has only one owner and no outstanding native operation.
        unsafe { AMediaExtractor_delete(self.0.as_ptr()) };
    }
}

pub(crate) struct Codec(NonNull<AMediaCodec>);

// SAFETY: The synchronous codec is exclusively owned and any leased buffer borrows it.
unsafe impl Send for Codec {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Feed { Waiting, Queued, End }

pub(crate) enum Output<'a> {
    Waiting,
    Format(Format),
    Buffer(Buffer<'a>),
}

pub(crate) struct Buffer<'a> {
    codec: &'a mut Codec,
    index: usize,
    pub(crate) info: AMediaCodecBufferInfo,
    render: bool,
}

impl Codec {
    /// # Safety
    /// A non-null window must be live for the entire codec session.
    pub(crate) unsafe fn decoder(format: &Format, window: *mut ANativeWindow) -> Result<Self, String> {
        // SAFETY: The caller provides the window lifetime; this format identifies the decoder MIME.
        unsafe { Self::open(format, window, false) }
    }

    pub(crate) fn buffer_decoder(format: &Format) -> Result<Self, String> {
        // SAFETY: Buffer mode has no external window to keep alive.
        unsafe { Self::open(format, ptr::null_mut(), false) }
    }

    pub(crate) fn encoder(format: &Format) -> Result<Self, String> {
        // SAFETY: A null window configures a buffer encoder with no external surface lifetime.
        unsafe { Self::open(format, ptr::null_mut(), true) }
    }

    unsafe fn open(format: &Format, window: *mut ANativeWindow, encode: bool) -> Result<Self, String> {
        let mime = format.text(c"mime").ok_or("Android media track has no MIME type")?;
        // SAFETY: MIME text is valid during creation; format and any window remain live through configuration.
        unsafe {
            let raw = if encode { AMediaCodec_createEncoderByType(mime.as_ptr()) } else { AMediaCodec_createDecoderByType(mime.as_ptr()) };
            let codec = Self(NonNull::new(raw).ok_or_else(|| format!("Android has no codec for {}", mime.to_string_lossy()))?);
            let flags = if encode { AMEDIACODEC_CONFIGURE_FLAG_ENCODE as u32 } else { 0 };
            status("configuring Android codec", AMediaCodec_configure(raw, format.0.as_ptr(), window, ptr::null_mut(), flags))?;
            status("starting Android codec", AMediaCodec_start(raw))?;
            Ok(codec)
        }
    }

    pub(crate) fn flush(&mut self) -> Result<(), String> {
        // SAFETY: The synchronous codec is started and no output is borrowed.
        status("flushing Android codec", unsafe { AMediaCodec_flush(self.0.as_ptr()) })
    }

    pub(crate) fn pcm(&mut self, samples: &[i16], channels: u16, pts: u64, end: bool) -> Result<(Feed, usize), String> {
        let frame = usize::from(channels);
        let mut copied = 0;
        let queued = self.input(0, |ptr, capacity| {
            copied = samples.len().min(capacity / size_of::<i16>()) / frame * frame;
            if !samples.is_empty() && copied == 0 { return Err("Android audio encoder input is smaller than one PCM frame".into()); }
            let bytes = copied * size_of::<i16>();
            // SAFETY: The destination fits the chosen initialized samples and does not alias them.
            unsafe { ptr.copy_from_nonoverlapping(samples.as_ptr().cast(), bytes) };
            Ok((bytes, pts, if end { EOS } else { 0 }))
        })?;
        Ok((queued, copied))
    }

    fn input(&mut self, timeout_us: i64, fill: impl FnOnce(*mut u8, usize) -> Result<(usize, u64, u32), String>) -> Result<Feed, String> {
        let raw = self.0.as_ptr();
        // SAFETY: The codec is live and exclusively owned with no other active codec calls.
        unsafe {
            let index = AMediaCodec_dequeueInputBuffer(raw, timeout_us);
            if index == AMEDIACODEC_INFO_TRY_AGAIN_LATER as isize { return Ok(Feed::Waiting); }
            let index = usize::try_from(index).map_err(|_| format!("dequeueing Android codec input failed: {index}"))?;
            let mut capacity = 0;
            let ptr = AMediaCodec_getInputBuffer(raw, index, &mut capacity);
            if ptr.is_null() || capacity > isize::MAX as usize { return Err("Android codec input buffer is invalid".into()); }
            let (bytes, pts, flags) = fill(ptr, capacity)?;
            if bytes > capacity { return Err("Android codec input exceeded its capacity".into()); }
            status("queueing Android codec input", AMediaCodec_queueInputBuffer(raw, index, 0, bytes, pts, flags))?;
            Ok(if flags & EOS != 0 { Feed::End } else { Feed::Queued })
        }
    }

    pub(crate) fn output(&mut self, timeout_us: i64) -> Result<Output<'_>, String> {
        let raw = self.0.as_ptr();
        let mut info = AMediaCodecBufferInfo { offset: 0, size: 0, presentationTimeUs: 0, flags: 0 };
        // SAFETY: The synchronous codec is live and `info` is writable.
        unsafe {
            let index = AMediaCodec_dequeueOutputBuffer(raw, &mut info, timeout_us);
            match i32::try_from(index).ok() {
                Some(AMEDIACODEC_INFO_OUTPUT_FORMAT_CHANGED) => Ok(Output::Format(Format::owned(AMediaCodec_getOutputFormat(raw))?)),
                Some(AMEDIACODEC_INFO_TRY_AGAIN_LATER | AMEDIACODEC_INFO_OUTPUT_BUFFERS_CHANGED) => Ok(Output::Waiting),
                _ if index >= 0 => Ok(Output::Buffer(Buffer { codec: self, index: index as usize, info, render: false })),
                _ => Err(format!("dequeueing Android codec output failed: {index}")),
            }
        }
    }
}

impl Drop for Codec {
    fn drop(&mut self) {
        // SAFETY: No outstanding buffers can outlive their codec's exclusive borrow.
        unsafe { AMediaCodec_delete(self.0.as_ptr()) };
    }
}

impl Buffer<'_> {
    pub(crate) fn bytes(&self) -> Result<&[u8], String> {
        let bytes = usize::try_from(self.info.size).map_err(|_| "negative Android codec output size")?;
        if bytes == 0 { return Ok(&[]); }
        let mut capacity = 0;
        // SAFETY: The index is leased until this Buffer's destructor; NDK returns the start
        // of valid data on Android's C API (not a Java ByteBuffer's base and position).
        let data = unsafe { AMediaCodec_getOutputBuffer(self.codec.0.as_ptr(), self.index, &mut capacity) };
        if data.is_null() || bytes > capacity { return Err("Android codec output buffer is truncated".into()); }
        // SAFETY: The NDK owns these initialized output bytes until release; the borrow cannot escape self.
        Ok(unsafe { std::slice::from_raw_parts(data, bytes) })
    }

    pub(crate) fn render(mut self) -> Result<(), String> {
        self.render = true;
        status("rendering Android codec output", self.release(true))
    }

    fn release(&mut self, render: bool) -> media_status_t {
        // SAFETY: NDK gave this output index to this buffer; each is released exactly once.
        unsafe { AMediaCodec_releaseOutputBuffer(self.codec.0.as_ptr(), self.index, render) }
    }
}

impl Drop for Buffer<'_> {
    fn drop(&mut self) {
        if !self.render { self.release(false); }
    }
}

pub(crate) struct Muxer {
    raw: NonNull<AMediaMuxer>,
    track: Option<usize>,
}

impl Muxer {
    pub(crate) fn mp4(file: &File) -> Result<Self, String> {
        // SAFETY: The writable descriptor is live; the muxer takes its own reference.
        let raw = unsafe { AMediaMuxer_new(file.as_raw_fd(), OutputFormat::AMEDIAMUXER_OUTPUT_FORMAT_MPEG_4) };
        Ok(Self { raw: NonNull::new(raw).ok_or("could not create Android MP4 writer")?, track: None })
    }

    pub(crate) fn start(&mut self, format: &Format) -> Result<(), String> {
        if self.track.is_some() { return Ok(()); }
        // SAFETY: The live muxer is not started, and the track format is live.
        unsafe {
            let track = AMediaMuxer_addTrack(self.raw.as_ptr(), format.0.as_ptr());
            let track = usize::try_from(track).map_err(|_| format!("adding Android MP4 audio track failed: {track}"))?;
            status("starting Android MP4 writer", AMediaMuxer_start(self.raw.as_ptr()))?;
            self.track = Some(track);
        }
        Ok(())
    }

    pub(crate) fn write(&mut self, buffer: &Buffer<'_>) -> Result<(), String> {
        let bytes = buffer.bytes()?;
        if bytes.is_empty() || buffer.info.flags & AMEDIACODEC_BUFFER_FLAG_CODEC_CONFIG != 0 { return Ok(()); }
        let track = self.track.ok_or("Android AAC encoder did not report its output format")?;
        let info = AMediaCodecBufferInfo { offset: 0, ..buffer.info };
        // SAFETY: The muxer and codec buffer remain live, with offset zero into the valid data slice.
        status("writing Android MP4 audio", unsafe { AMediaMuxer_writeSampleData(self.raw.as_ptr(), track, bytes.as_ptr(), &info) })
    }

    pub(crate) fn finish(mut self) -> Result<(), String> {
        if self.track.take().is_some() {
            // SAFETY: This owner started the live muxer and stops it before deletion.
            status("finishing Android MP4 audio", unsafe { AMediaMuxer_stop(self.raw.as_ptr()) })?;
        }
        Ok(())
    }
}

impl Drop for Muxer {
    fn drop(&mut self) {
        // SAFETY: This owner deletes the live muxer once; the NDK closes its own file reference.
        unsafe { AMediaMuxer_delete(self.raw.as_ptr()) };
    }
}
