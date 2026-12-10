//! Take a photo on Android or in a browser and read it as a [`FileHandle`].
//!
//! Call from a user gesture. The camera app or browser may ignore the facing hint.
//! Desktop, iOS, and headless runs return [`CaptureResult::Unsupported`].

use crate::{FileHandle, Tx};

#[cfg(target_os = "android")]
use crate::platform::android::bridge::capture_photo as capture;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
use web::capture;

/// Preferred camera when the device has more than one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraFacing {
    /// The outward-facing camera.
    #[default]
    Back,
    /// The camera facing the person using the device.
    Front,
}

/// Options for taking one photo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaptureOptions {
    facing: CameraFacing,
}

impl CaptureOptions {
    /// Creates options that prefer the back camera.
    pub fn new() -> Self {
        Self::default()
    }

    /// Hints which camera to use. The platform can ignore the hint.
    pub fn facing(mut self, facing: CameraFacing) -> Self {
        self.facing = facing;
        self
    }

    /// The requested camera facing.
    pub fn camera_facing(&self) -> CameraFacing {
        self.facing
    }
}

/// Outcome of a request to take one photo.
#[derive(Clone, Debug)]
pub enum CaptureResult {
    /// A handle to the returned photo. Keep a clone alive while reading it.
    Captured(FileHandle),
    /// The person closed the camera or picker without returning a photo.
    Cancelled,
    /// The operating system or browser denied access.
    Denied,
    /// No camera launcher is available in this environment.
    Unsupported,
    /// The request could not complete. The string describes why.
    Failed(String),
}

impl Tx {
    /// Takes one photo through the system camera and calls `reply` once on the UI thread.
    ///
    /// Call inside a press or other user gesture so a browser can open its capture input.
    /// Browsers may show a file picker instead of a camera. Read the returned handle with
    /// [`FileHandle::read`] rather than relying on a local path. Use an app handle to update
    /// Hobel state from the reply, as with [`Tx::share_then`].
    ///
    /// ```no_run
    /// use hobel::{CameraFacing, CaptureOptions, CaptureResult, el};
    /// let _ = el().on_press_tx(|_: &mut (), tx| {
    ///     tx.capture_photo(CaptureOptions::new().facing(CameraFacing::Front), |result| {
    ///         if let CaptureResult::Captured(photo) = result {
    ///             println!("Captured {}", photo.name());
    ///         }
    ///     });
    /// });
    /// ```
    pub fn capture_photo(
        &mut self,
        options: CaptureOptions,
        reply: impl FnOnce(CaptureResult) + 'static,
    ) {
        if cfg!(test)
            || crate::credentials::headless_runtime_noted()
            || crate::tooling::headless_run().is_some()
            || crate::is_headless()
        {
            reply(CaptureResult::Unsupported);
            return;
        }
        capture(options, reply);
    }
}

#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn capture(_: CaptureOptions, reply: impl FnOnce(CaptureResult) + 'static) {
    reply(CaptureResult::Unsupported);
}

#[cfg(any(target_os = "android", test))]
pub(crate) fn android_result(
    status: i32,
    photo: Option<FileHandle>,
    message: Option<String>,
) -> CaptureResult {
    match status {
        0 => photo.map_or_else(
            || CaptureResult::Failed("camera returned no photo".into()),
            CaptureResult::Captured,
        ),
        1 => CaptureResult::Cancelled,
        2 => CaptureResult::Denied,
        3 => CaptureResult::Unsupported,
        _ => {
            CaptureResult::Failed(message.unwrap_or_else(|| "Android camera capture failed".into()))
        }
    }
}

#[cfg(test)]
mod tests;
