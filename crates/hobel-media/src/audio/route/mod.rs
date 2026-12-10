//! List and choose playback routes. Query or change routes off the UI thread.

#[cfg(target_os = "android")]
pub mod android;
#[cfg(any(target_os = "android", target_os = "linux", test))]
mod device;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(test)]
mod tests;
#[cfg(any(test, not(any(target_os = "android", target_os = "linux"))))]
mod unsupported;

#[cfg(target_os = "android")]
use android as backend;
#[cfg(target_os = "linux")]
use linux as backend;
#[cfg(not(any(target_os = "android", target_os = "linux")))]
use unsupported as backend;

/// How an audio output is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AudioRouteKind {
    /// Built-in loudspeaker.
    Speaker,
    /// Built-in receiver held to the ear.
    Earpiece,
    /// Wired headphones or headset.
    WiredHeadset,
    /// Bluetooth audio, including Bluetooth LE.
    Bluetooth,
    /// USB audio interface or headset.
    Usb,
    /// HDMI or DisplayPort audio.
    Hdmi,
    /// Audio output with no more specific known kind.
    Other,
}

/// An output that the platform reports as available.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioRouteDevice {
    /// Opaque platform identifier to give to [`select_audio_route`]. IDs may change on reconnect.
    pub id: String,
    /// Human-readable device name.
    pub name: String,
    /// Connection type, when known.
    pub kind: AudioRouteKind,
    /// The default for new playback: the system default on Linux, Hobel's selection on Android.
    pub is_default: bool,
    /// The device is carrying playback as reported by this backend.
    pub is_active: bool,
}

/// Why the requested route could not be selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioRouteError {
    /// The platform or audio service does not expose routes.
    Unsupported,
    /// The given ID does not name an available device.
    NotFound,
    /// The backend could not apply the route.
    Failed(String),
}

impl std::fmt::Display for AudioRouteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported => f.write_str("audio routing is unavailable"),
            Self::NotFound => f.write_str("audio route not found"),
            Self::Failed(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for AudioRouteError {}

/// Lists playback routes, or an empty list when the audio service is unavailable.
/// On Linux this reads PulseAudio or the PipeWire PulseAudio server. On Android, first call
/// `audio::route::android::register_jni` from the host with an application context.
///
/// ```no_run
/// for device in hobel_media::list_audio_output_devices() {
///     println!("{}: {}", device.id, device.name);
/// }
/// ```
pub fn list_audio_output_devices() -> Vec<AudioRouteDevice> {
    backend::list()
}

/// Returns the active output, preferring the default if it is active. If no output is active,
/// returns the default when known. Android observes Hobel's open PCM outputs.
pub fn current_audio_route() -> Option<AudioRouteDevice> {
    let devices = list_audio_output_devices();
    devices
        .into_iter()
        .filter(|d| d.is_active || d.is_default)
        .max_by_key(|d| (d.is_active, d.is_default))
}

/// Selects a device from [`list_audio_output_devices`]. Linux changes the default sink and, if
/// applicable, its port; the server decides whether already-playing streams follow the default.
/// Android selects the device for Hobel PCM output, not for other apps. Open Hobel outputs apply
/// the selection on their next write, so a device that disconnects in the meantime may fail.
pub fn select_audio_route(id: &str) -> Result<(), AudioRouteError> {
    backend::select(id)
}
