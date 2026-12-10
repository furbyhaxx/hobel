//! Media playback, live camera capture, audio routing, and recording for Hobel.

#[cfg(target_os = "android")]
mod aaudio;
pub mod audio;
pub mod camera;
mod lock;
#[cfg(target_os = "android")]
mod media_ndk;
pub mod native_surface;
pub mod recorder;
pub mod session;
pub mod video;
#[cfg(all(test, not(target_os = "windows")))]
#[path = "video/windows/state.rs"]
#[allow(dead_code)]
mod windows_state;

pub use audio::AudioBackend;
pub use audio::AudioEvent;
pub use audio::AudioInputCallback;
pub use audio::AudioInputConfig;
pub use audio::AudioInputDevice;
pub use audio::AudioInputError;
pub use audio::AudioInputFeeder;
pub use audio::AudioInputState;
pub use audio::AudioInputStream;
pub use audio::AudioOutput;
pub use audio::AudioOutputError;
pub use audio::AudioOutputSpec;
pub use audio::AudioOutputState;
pub use audio::AudioPosition;
pub use audio::AudioPushError;
pub use audio::AudioRouteDevice;
pub use audio::AudioRouteError;
pub use audio::AudioRouteKind;
pub use audio::SampleFormat;
pub use audio::current_audio_route;
pub use audio::list_audio_input_devices;
pub use audio::list_audio_output_devices;
pub use audio::select_audio_route;
pub use camera::CameraConfig;
pub use camera::CameraFacing;
pub use camera::CameraState;
pub use camera::CameraStream;
pub use native_surface::NativeSurface;
pub use native_surface::SurfaceFit;
pub use recorder::FakeMicrophone;
pub use recorder::Level;
pub use recorder::MicPermission;
pub use recorder::RecordFormat;
pub use recorder::Recorder;
pub use recorder::RecorderState;
pub use recorder::Recording;
pub use session::AudioFocusEvent;
pub use session::MediaAction;
pub use session::MediaControls;
pub use session::MediaMetadata;
pub use session::MediaPlaybackStatus;
pub use session::MediaSession;
pub use video::MediaRequest;
pub use video::MediaSource;
pub use video::Player;
pub use video::PlayerState;
pub use video::Thumbnail;
pub use video::ThumbnailPrecision;
pub use video::ThumbnailRequest;
pub use video::Thumbnails;
pub use video::Video;
