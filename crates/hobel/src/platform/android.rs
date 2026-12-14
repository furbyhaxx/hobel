//! Native Android host (`HobelView` / `HobelActivity` over JNI and `ANativeWindow`).
//!
//! The pure lifecycle state machine (`machine`), in-activity page stack (`stack`), document
//! picker state (`picker`), text input (`input`), touch translation (`touch`), and haptic
//! constant mapper (`haptics`) compile on every test target so surface loss, repeated
//! background trips, rotation, insets, keyboard overlap, dark mode, `open_window` stacking,
//! `WindowHandle` routing, `on_close_request`, `on_close`, Escape-first Back navigation,
//! document picking, touch input, text input, and API-level haptic dispatch are verified
//! off-device too.

#[cfg(target_os = "android")]
mod a11y;
pub(crate) mod autofill;
mod back;
#[cfg(target_os = "android")]
pub(crate) mod bridge;
#[cfg(target_os = "android")]
pub(crate) mod document;
pub(crate) mod editor;
#[cfg(test)]
mod editor_tests;
pub(crate) mod haptics;
#[cfg(target_os = "android")]
mod host;
pub(crate) mod ime_window;
#[cfg(test)]
mod ime_window_tests;
pub(crate) mod input;
#[cfg(test)]
mod input_tests;
#[cfg(all(
    any(target_os = "android", test),
    any(debug_assertions, feature = "tooling"),
    not(target_arch = "wasm32")
))]
mod inspect;
#[cfg(target_os = "android")]
mod jni_strings;
#[cfg(target_os = "android")]
mod links;
#[cfg(target_os = "android")]
mod logcat;
pub(crate) mod machine;
#[cfg(test)]
mod machine_tests;
mod page;
#[cfg(any(target_os = "android", test))]
pub mod permissions;
pub(crate) mod picker;
#[cfg(test)]
mod picker_tests;
mod pointer;
pub(crate) mod preferences;
pub(crate) mod selection;
#[cfg(target_os = "android")]
mod selection_jni;
#[cfg(test)]
mod selection_tests;
pub(crate) mod stack;
#[cfg(test)]
mod stack_tests;
#[cfg(test)]
mod system_api_tests;
#[cfg(any(target_os = "android", test))]
mod surface;
#[cfg(target_os = "android")]
pub(crate) mod system_api;
pub(crate) mod touch;
#[cfg(test)]
mod touch_tests;

#[cfg(target_os = "android")]
pub(crate) use bridge::{clipboard_revision, open_url};
#[cfg(target_os = "android")]
pub use bridge::install_apk;
#[cfg(target_os = "android")]
pub use host::jni_on_load;
#[cfg(target_os = "android")]
pub(crate) use host::{notify_opened, post_message_dialog, run, run_windows};
#[cfg(target_os = "android")]
pub use links::handle_open_url;

/// `winit`'s Android backend links `android-activity`'s `NativeActivity` glue, whose exported
/// `ANativeActivity_onCreate` calls `android_main`. Hobel hosts Android apps through
/// `dev.hobel.HobelView` (`JNI_OnLoad`), so that glue never runs; this no-op satisfies the
/// symbol so Android's dynamic loader accepts the `.so`.
#[cfg(target_os = "android")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(_: winit::platform::android::activity::AndroidApp) {}
