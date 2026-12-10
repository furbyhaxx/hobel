//! Open system settings or change the device's presentation while your app is in use.

use std::cell::Cell;

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod settings;
#[cfg(target_arch = "wasm32")]
mod web;

/// The app's requested screen orientation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScreenOrientation {
    /// Let the system choose the orientation.
    #[default]
    Auto,
    /// Keep the screen in a portrait orientation.
    Portrait,
    /// Keep the screen in a landscape orientation.
    Landscape,
}

/// The app's requested visibility for system status and navigation bars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SystemBarsMode {
    /// Show system bars as usual.
    #[default]
    Normal,
    /// Hide system bars when the platform allows it.
    Hidden,
    /// Hide system bars and allow a swipe to show them temporarily on Android.
    Immersive,
}

thread_local! {
    static ORIENTATION: Cell<ScreenOrientation> = const { Cell::new(ScreenOrientation::Auto) };
    static BARS: Cell<SystemBarsMode> = const { Cell::new(SystemBarsMode::Normal) };
}

/// Returns the orientation last requested on this UI thread, not the observed device orientation.
pub fn screen_orientation() -> ScreenOrientation { ORIENTATION.with(Cell::get) }

/// Returns the system bars mode last requested on this UI thread.
pub fn system_bars() -> SystemBarsMode { BARS.with(Cell::get) }

/// Opens the app's settings on Android, Privacy settings on macOS, or Installed apps on Windows.
/// Returns `false` if settings couldn't be opened or this platform doesn't support it.
/// Call on the UI thread.
pub fn open_app_settings() -> bool {
    if headless() { return false; }
    #[cfg(target_os = "android")]
    { crate::platform::android::system_api::open_app_settings() }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    { settings::open() }
    #[cfg(not(any(target_os = "android", target_os = "macos", target_os = "windows")))]
    false
}

impl crate::Tx {
    /// Opens system settings. See [`open_app_settings`] for the destination on each platform.
    pub fn open_app_settings(&mut self) -> bool { open_app_settings() }

    /// Requests a screen orientation on Android and web. Other targets record the request only.
    /// The browser may require fullscreen and a user gesture. Read the request with
    /// [`screen_orientation`].
    pub fn set_screen_orientation(&mut self, orientation: ScreenOrientation) {
        ORIENTATION.set(orientation);
        if headless() { return; }
        #[cfg(target_os = "android")]
        crate::platform::android::system_api::set_screen_orientation(orientation);
        #[cfg(target_arch = "wasm32")]
        web::apply_orientation(orientation);
    }

    /// Shows or hides Android system bars. On web, `Hidden` and `Immersive` both request
    /// fullscreen; call from a user gesture. Other targets record the request only. Read it with
    /// [`system_bars`].
    pub fn set_system_bars(&mut self, mode: SystemBarsMode) {
        BARS.set(mode);
        if headless() { return; }
        #[cfg(target_os = "android")]
        crate::platform::android::system_api::set_system_bars(mode);
        #[cfg(target_arch = "wasm32")]
        web::apply_bars(mode);
    }
}

pub(crate) fn headless() -> bool {
    cfg!(test)
        || crate::credentials::headless_runtime_noted()
        || crate::tooling::headless_run().is_some()
        || crate::is_headless()
}

#[cfg(test)]
mod tests;
