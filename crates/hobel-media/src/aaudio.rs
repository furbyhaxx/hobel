//! Owning bindings to the API 26 AAudio blocking I/O interface.

#![allow(unsafe_code)]

use crate::SampleFormat;
use ndk_sys::*;
use std::ffi::{CStr, c_void};
use std::fmt;
use std::ptr::{self, NonNull};
use std::sync::OnceLock;

const IO_TIMEOUT_NS: i64 = 100_000_000;

type SetBuilderI32Fn = unsafe extern "C" fn(*mut AAudioStreamBuilder, i32);

struct Api28BuilderFns {
    set_usage: Option<SetBuilderI32Fn>,
    set_content_type: Option<SetBuilderI32Fn>,
}

fn api28_builder_fns() -> &'static Api28BuilderFns {
    static FNS: OnceLock<Api28BuilderFns> = OnceLock::new();
    FNS.get_or_init(|| {
        // SAFETY: `libaaudio.so` is already linked into the process; loading symbols by exact
        // NDK API 28+ C signature returns null on API 26–27 devices without failing dlopen.
        unsafe {
            let handle = libc::dlopen(c"libaaudio.so".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
            if handle.is_null() {
                return Api28BuilderFns {
                    set_usage: None,
                    set_content_type: None,
                };
            }
            let load = |sym: &CStr| -> Option<SetBuilderI32Fn> {
                let ptr: *mut c_void = libc::dlsym(handle, sym.as_ptr());
                if ptr.is_null() {
                    None
                } else {
                    Some(std::mem::transmute::<*mut c_void, SetBuilderI32Fn>(ptr))
                }
            };
            Api28BuilderFns {
                set_usage: load(c"AAudioStreamBuilder_setUsage"),
                set_content_type: load(c"AAudioStreamBuilder_setContentType"),
            }
        }
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Error(i32);

impl Error {
    pub(crate) fn disconnected(self) -> bool {
        self.0 == AAUDIO_ERROR_DISCONNECTED
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // SAFETY: AAudio returns a static NUL-terminated diagnostic for any result code.
        let text = unsafe { CStr::from_ptr(AAudio_convertResultToText(self.0)) };
        write!(f, "AAudio: {} ({})", text.to_string_lossy(), self.0)
    }
}

fn checked(result: i32) -> Result<i32, Error> {
    if result >= 0 {
        Ok(result)
    } else {
        Err(Error(result))
    }
}

fn frames(result: i32) -> Result<usize, Error> {
    match result {
        AAUDIO_ERROR_TIMEOUT | AAUDIO_ERROR_WOULD_BLOCK => Ok(0),
        n => checked(n).map(|n| n as usize),
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Config {
    pub(crate) format: SampleFormat,
    pub(crate) rate: u32,
    pub(crate) channels: u16,
}

impl Config {
    fn frame_bytes(self) -> usize {
        usize::from(self.channels) * self.format.bytes_per_sample()
    }
}

pub(crate) struct Stream {
    raw: NonNull<AAudioStream>,
    config: Config,
}

// SAFETY: AAudio handles can move between threads. No callback or concurrent native I/O is used;
// the sole owner accesses the stream serially, and only that owner closes it.
unsafe impl Send for Stream {}

impl Stream {
    pub(crate) fn output(config: Config, device: Option<i32>) -> Result<Self, Error> {
        Self::open(config, AAUDIO_DIRECTION_OUTPUT, device)
    }

    pub(crate) fn input(config: Config) -> Result<Self, Error> {
        Self::open(config, AAUDIO_DIRECTION_INPUT, None)
    }

    fn open(config: Config, direction: u32, device: Option<i32>) -> Result<Self, Error> {
        let format = match config.format {
            SampleFormat::I16 => AAUDIO_FORMAT_PCM_I16,
            SampleFormat::F32 => AAUDIO_FORMAT_PCM_FLOAT,
        };
        let mut builder = ptr::null_mut();
        let mut raw = ptr::null_mut();
        // SAFETY: Valid out-pointers; the builder is held only here and deleted after open.
        unsafe {
            checked(AAudio_createStreamBuilder(&mut builder))?;
            let builder = NonNull::new(builder)
                .ok_or(Error(AAUDIO_ERROR_NULL))?
                .as_ptr();
            AAudioStreamBuilder_setDirection(builder, direction as i32);
            AAudioStreamBuilder_setFormat(builder, format);
            AAudioStreamBuilder_setChannelCount(builder, i32::from(config.channels));
            AAudioStreamBuilder_setSampleRate(builder, config.rate as i32);
            if let Some(id) = device {
                AAudioStreamBuilder_setDeviceId(builder, id);
            }
            if direction == AAUDIO_DIRECTION_OUTPUT {
                // Media playback on Android (especially Bluetooth A2DP) must use the shared
                // media path with `USAGE_MEDIA` and a generous buffer capacity rather than an
                // unspecified/low-latency stream, so A2DP bursty drains never underrun.
                AAudioStreamBuilder_setSharingMode(builder, AAUDIO_SHARING_MODE_SHARED as i32);
                AAudioStreamBuilder_setPerformanceMode(
                    builder,
                    AAUDIO_PERFORMANCE_MODE_NONE as i32,
                );
                let api28 = api28_builder_fns();
                if let Some(set_usage) = api28.set_usage {
                    set_usage(builder, AAUDIO_USAGE_MEDIA as i32);
                }
                if let Some(set_content_type) = api28.set_content_type {
                    set_content_type(builder, AAUDIO_CONTENT_TYPE_SPEECH as i32);
                }
                let target_capacity =
                    ((u64::from(config.rate) * 320) / 1000).clamp(4_096, 131_072) as i32;
                AAudioStreamBuilder_setBufferCapacityInFrames(builder, target_capacity);
            }
            // Blocking reads/writes use the shared mixer, not the low-latency callback path.
            let result = AAudioStreamBuilder_openStream(builder, &mut raw);
            AAudioStreamBuilder_delete(builder);
            checked(result)?;
        }
        let stream = Self {
            raw: NonNull::new(raw).ok_or(Error(AAUDIO_ERROR_NULL))?,
            config,
        };
        // SAFETY: The opened stream is owned by `stream` and has not been started.
        unsafe {
            if AAudioStream_getFormat(raw) != format {
                return Err(Error(AAUDIO_ERROR_INVALID_FORMAT));
            }
            if AAudioStream_getSampleRate(raw) != config.rate as i32 {
                return Err(Error(AAUDIO_ERROR_INVALID_RATE));
            }
            if AAudioStream_getChannelCount(raw) != i32::from(config.channels) {
                return Err(Error(AAUDIO_ERROR_OUT_OF_RANGE));
            }
            if device.is_some_and(|id| id != AAudioStream_getDeviceId(raw)) {
                return Err(Error(AAUDIO_ERROR_UNAVAILABLE));
            }
            if direction == AAUDIO_DIRECTION_OUTPUT {
                // Raise the active AAudio FIFO size from the default (~2 bursts, too small for
                // Bluetooth A2DP jitter) to ~200 ms (or the stream's full capacity, whichever is
                // smaller). AAudio clamps the request to `[framesPerBurst, bufferCapacity]`.
                let capacity = AAudioStream_getBufferCapacityInFrames(raw);
                let burst = AAudioStream_getFramesPerBurst(raw).max(1);
                if capacity > burst {
                    let min_frames = (burst as u64).saturating_mul(4).min(capacity as u64);
                    let target = ((u64::from(config.rate) * 200) / 1000)
                        .clamp(min_frames, capacity as u64)
                        as i32;
                    let aligned = ((target + burst - 1) / burst) * burst;
                    let _ = AAudioStream_setBufferSizeInFrames(raw, aligned.min(capacity));
                }
            }
        }
        Ok(stream)
    }

    pub(crate) fn device_id(&self) -> i32 {
        // SAFETY: The stream owns the live AAudio handle.
        unsafe { AAudioStream_getDeviceId(self.raw.as_ptr()) }
    }

    pub(crate) fn start(&mut self) -> Result<(), Error> {
        // SAFETY: Exclusive ownership; no other caller is operating on this stream.
        checked(unsafe { AAudioStream_requestStart(self.raw.as_ptr()) }).map(|_| ())
    }

    pub(crate) fn write(&mut self, pcm: &[u8]) -> Result<usize, Error> {
        let count = (pcm.len() / self.config.frame_bytes()).min(i32::MAX as usize);
        // SAFETY: The source contains at least `count` complete frames in the negotiated format.
        frames(unsafe {
            AAudioStream_write(
                self.raw.as_ptr(),
                pcm.as_ptr().cast(),
                count as i32,
                IO_TIMEOUT_NS,
            )
        })
    }

    pub(crate) fn read_i16(&mut self, pcm: &mut [i16]) -> Result<usize, Error> {
        if self.config.format != SampleFormat::I16 {
            return Err(Error(AAUDIO_ERROR_INVALID_FORMAT));
        }
        let count = (pcm.len() / usize::from(self.config.channels)).min(i32::MAX as usize);
        // SAFETY: The destination contains at least `count` frames of writable interleaved i16.
        frames(unsafe {
            AAudioStream_read(
                self.raw.as_ptr(),
                pcm.as_mut_ptr().cast(),
                count as i32,
                IO_TIMEOUT_NS,
            )
        })
    }

    pub(crate) fn queued(&mut self) -> Result<u64, Error> {
        let raw = self.raw.as_ptr();
        let (mut position, mut time) = (0i64, 0i64);
        // SAFETY: The getters use the live owned stream and writable timestamp outputs.
        let (state, written, read, timestamp) = unsafe {
            (
                AAudioStream_getState(raw),
                AAudioStream_getFramesWritten(raw),
                AAudioStream_getFramesRead(raw),
                AAudioStream_getTimestamp(raw, libc::CLOCK_MONOTONIC, &mut position, &mut time),
            )
        };
        if state == AAUDIO_STREAM_STATE_DISCONNECTED as i32
            || timestamp == AAUDIO_ERROR_DISCONNECTED
        {
            return Err(Error(AAUDIO_ERROR_DISCONNECTED));
        }
        let consumed = if timestamp == AAUDIO_OK {
            let mut now = libc::timespec {
                tv_sec: 0,
                tv_nsec: 0,
            };
            // SAFETY: The clock and writable timespec match the AAudio timestamp clock.
            if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) } == 0 {
                let ns = (now.tv_sec as i128) * 1_000_000_000 + (now.tv_nsec as i128);
                let frames = (ns - i128::from(time)) * i128::from(self.config.rate) / 1_000_000_000;
                (i128::from(position) + frames).clamp(0, i128::from(i64::MAX)) as i64
            } else {
                position
            }
        } else {
            read
        };
        Ok(written.saturating_sub(consumed).max(0) as u64)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: The owner closes exactly once, with no in-flight read/write or callback.
        unsafe { AAudioStream_close(self.raw.as_ptr()) };
    }
}
