//! Capture a live camera preview into a [`NativeSurface`].

#[cfg(target_os = "android")]
mod android;
mod machine;
#[cfg(test)]
mod tests;
#[cfg(not(any(
    target_os = "android",
    all(target_arch = "wasm32", feature = "web-video")
)))]
mod unsupported;
#[cfg(all(target_arch = "wasm32", feature = "web-video"))]
mod web;
#[cfg(any(test, target_os = "android"))]
mod yuv;

#[cfg(target_os = "android")]
use android as backend;
#[cfg(not(any(
    target_os = "android",
    all(target_arch = "wasm32", feature = "web-video")
)))]
use unsupported as backend;
#[cfg(all(target_arch = "wasm32", feature = "web-video"))]
use web as backend;

use hobel_core::Waker;
use hobel_core::machine::{Attempt, Seq};
#[cfg(all(target_arch = "wasm32", feature = "web-video"))]
use std::rc::Rc as Handle;
#[cfg(not(all(target_arch = "wasm32", feature = "web-video")))]
use std::sync::Arc as Handle;
use std::sync::{Arc, Mutex};

use crate::lock::lock;
use crate::native_surface::{ByteFrame, NativeSurface, Orient};
use machine::{Effect, Event, State, step};

/// Which direction the camera faces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraFacing {
    /// Rear-facing camera, away from the viewer.
    #[default]
    Back,
    /// Front-facing camera, toward the viewer.
    Front,
}

/// Camera capture preferences. Backends choose the closest supported size and frame rate.
#[derive(Clone, Copy, Debug)]
pub struct CameraConfig {
    facing: CameraFacing,
    width: u32,
    height: u32,
    fps: u32,
    mirrored: Option<bool>,
}

impl Default for CameraConfig {
    fn default() -> Self {
        Self {
            facing: CameraFacing::Back,
            width: 640,
            height: 480,
            fps: 30,
            mirrored: None,
        }
    }
}

impl CameraConfig {
    /// Selects the camera direction (a preference on the web). Defaults to the rear camera.
    pub fn facing(mut self, facing: CameraFacing) -> Self {
        self.facing = facing;
        self
    }
    /// Requests a frame width in pixels, clamped to the surface's supported range.
    pub fn width(mut self, width: u32) -> Self {
        self.width = width.clamp(1, 16384);
        self
    }
    /// Requests a frame height in pixels, clamped to the surface's supported range.
    pub fn height(mut self, height: u32) -> Self {
        self.height = height.clamp(1, 16384);
        self
    }
    /// Requests a frame rate in frames per second. Zero is treated as one.
    pub fn fps(mut self, fps: u32) -> Self {
        self.fps = fps.clamp(1, i32::MAX as u32);
        self
    }
    /// Sets the horizontal preview flip. Otherwise only the front preview is mirrored.
    pub fn mirrored(mut self, mirrored: bool) -> Self {
        self.mirrored = Some(mirrored);
        self
    }
}

/// Current state of a [`CameraStream`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CameraState {
    /// Capture has not started, or has been stopped.
    Stopped,
    /// Waiting for the camera or a permission prompt.
    Starting,
    /// The camera is feeding the preview.
    Running,
    /// The operating system or browser denied camera access.
    PermissionDenied,
    /// This build or device has no supported camera backend or requested camera.
    Unsupported,
    /// Capture could not start or failed in progress.
    Failed(String),
}

/// A cloneable handle to a live camera preview. All clones share capture and the latest frame.
/// Call [`Self::stop`] when done; dropping the last handle also releases capture.
/// On Android the host must declare `android.permission.CAMERA` and request it before starting.
/// Android frames use sensor orientation relative to the device's natural orientation.
/// On the web, start from a secure context with permission to use `getUserMedia`.
///
/// ```no_run
/// use hobel_media::{CameraConfig, CameraFacing, CameraStream};
/// let camera = CameraStream::new(CameraConfig::default().facing(CameraFacing::Front));
/// camera.start();
/// let preview = camera.surface().clone();
/// // Draw `preview` and keep `camera` alive until the preview closes.
/// camera.stop();
/// ```
#[derive(Clone)]
pub struct CameraStream(Handle<Shared>);

struct Control {
    seq: Seq,
    state: State,
    frame_id: u64,
    waker: Option<Waker>,
}

struct Shared {
    surface: NativeSurface,
    control: Mutex<Control>,
    config: CameraConfig,
    synthetic: bool,
    #[cfg(target_os = "android")]
    worker: android::Worker,
    #[cfg(all(target_arch = "wasm32", feature = "web-video"))]
    capture: std::cell::RefCell<Option<(Attempt, web::Capture)>>,
}

impl CameraStream {
    /// Creates a stopped stream using the platform camera backend.
    pub fn new(config: CameraConfig) -> Self {
        Self::with_source(config, false)
    }

    /// Creates a stopped stream without hardware. Start it before pushing synthetic frames.
    pub fn synthetic(config: CameraConfig) -> Self {
        Self::with_source(config, true)
    }

    fn with_source(config: CameraConfig, synthetic: bool) -> Self {
        let surface = NativeSurface::new();
        surface.set_mirrored(
            config
                .mirrored
                .unwrap_or(config.facing == CameraFacing::Front),
        );
        Self(Handle::new(Shared {
            surface,
            control: Mutex::new(Control {
                seq: Seq::default(),
                state: State::Stopped,
                frame_id: 0,
                waker: None,
            }),
            config,
            synthetic,
            #[cfg(target_os = "android")]
            worker: android::Worker::default(),
            #[cfg(all(target_arch = "wasm32", feature = "web-video"))]
            capture: std::cell::RefCell::new(None),
        }))
    }

    /// The latest-frame surface, suitable for drawing as a camera preview.
    pub fn surface(&self) -> &NativeSurface {
        &self.0.surface
    }

    /// Starts capture, or retries a previous failure. Repeated calls while active do nothing.
    pub fn start(&self) {
        let effects = {
            let mut control = lock(&self.0.control);
            if control.state.attempt().is_some() {
                return;
            }
            let attempt = control.seq.next();
            step(&mut control.state, Event::Start(attempt))
        };
        for effect in effects {
            if let Effect::Open(attempt) = effect {
                self.0.wake();
                if !self.0.active(attempt) {
                    return;
                }
                if self.0.synthetic {
                    self.0.opened(attempt, Ok(()));
                } else {
                    backend::start(&self.0, attempt, self.0.config);
                }
            }
        }
    }

    /// Requests capture to stop, clears the preview, and ignores callbacks from that attempt.
    pub fn stop(&self) {
        let (effect, surface_wake, wake) = {
            let mut control = lock(&self.0.control);
            let Some(effect) = step(&mut control.state, Event::Stop).into_iter().next() else {
                return;
            };
            (
                effect,
                self.0.surface.clear_deferred(),
                control.waker.clone(),
            )
        };
        if let Effect::Close(Some(attempt)) = effect {
            self.0.close(attempt);
        }
        notify(surface_wake, wake);
    }

    /// Returns a snapshot of the current state.
    pub fn state(&self) -> CameraState {
        lock(&self.0.control).state.public()
    }

    /// Wakes the app on state changes and new frames, outside the camera and surface locks.
    pub fn set_waker(&self, waker: Waker) {
        let old = lock(&self.0.control).waker.replace(waker);
        drop(old);
    }

    /// Publishes a CPU frame to a running synthetic stream. Errors on a live or stopped stream.
    pub fn push_synthetic_frame(&self, frame: ByteFrame) -> Result<(), String> {
        if !self.0.synthetic {
            return Err("camera stream is not synthetic".into());
        }
        let attempt = lock(&self.0.control)
            .state
            .attempt()
            .ok_or("camera stream is stopped")?;
        if !self.0.bytes(attempt, frame, Orient::UP)? {
            return Err("camera stream is not running".into());
        }
        Ok(())
    }
}

impl Shared {
    fn active(&self, attempt: Attempt) -> bool {
        lock(&self.control).state.attempt() == Some(attempt)
    }

    fn wake(&self) {
        let wake = lock(&self.control).waker.clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    fn opened(&self, attempt: Attempt, result: Result<(), machine::Failure>) {
        let (effect, surface_wake, wake) = {
            let mut control = lock(&self.control);
            let Some(effect) = step(&mut control.state, Event::Opened(attempt, result))
                .into_iter()
                .next()
            else {
                return;
            };
            let surface_wake = if matches!(effect, Effect::Close(_)) {
                self.surface.clear_deferred()
            } else {
                None
            };
            (effect, surface_wake, control.waker.clone())
        };
        if let Effect::Close(Some(attempt)) = effect {
            self.close(attempt);
        }
        notify(surface_wake, wake);
    }

    fn bytes(&self, attempt: Attempt, frame: ByteFrame, orient: Orient) -> Result<bool, String> {
        self.publish(attempt, |id| {
            self.surface.push_bytes_deferred(frame, id, orient)
        })
    }

    fn publish(
        &self,
        attempt: Attempt,
        publish: impl FnOnce(u64) -> Result<Option<Waker>, String>,
    ) -> Result<bool, String> {
        let (surface_wake, wake) = {
            let mut control = lock(&self.control);
            if step(&mut control.state, Event::Frame(attempt)).is_empty() {
                return Ok(false);
            }
            control.frame_id = control.frame_id.wrapping_add(1);
            (publish(control.frame_id)?, control.waker.clone())
        };
        notify(surface_wake, wake);
        Ok(true)
    }

    fn close(&self, attempt: Attempt) {
        #[cfg(target_os = "android")]
        self.worker.stop(attempt);
        #[cfg(all(target_arch = "wasm32", feature = "web-video"))]
        let old = {
            let mut capture = self.capture.borrow_mut();
            if capture.as_ref().is_some_and(|(id, _)| *id == attempt) {
                capture.take()
            } else {
                None
            }
        };
        #[cfg(all(target_arch = "wasm32", feature = "web-video"))]
        drop(old);
        let _ = attempt;
    }
}

fn notify(surface: Option<Waker>, state: Option<Waker>) {
    if let Some(state) = state
        .as_ref()
        .filter(|w| surface.as_ref().is_none_or(|s| !Arc::ptr_eq(w, s)))
    {
        state();
    }
    if let Some(surface) = surface {
        surface();
    }
}
