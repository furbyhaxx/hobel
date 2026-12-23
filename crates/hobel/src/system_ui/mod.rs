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

/// Icon contrast choice for one Android system bar (status bar or navigation bar).
///
/// Note that Android's native light-appearance flags
/// (`WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS`,
/// `WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS`,
/// `View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR`, and `View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR`)
/// mean a light bar background with **dark** icons. Here, [`Light`](Self::Light) selects
/// **light icons** (for dark app content) and [`Dark`](Self::Dark) selects **dark icons** (for
/// light app content, setting Android's light-appearance flag).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SystemBarIcons {
    /// Follow the system's night/light setting (`Configuration.uiMode`).
    #[default]
    Auto,
    /// Render light (white) bar icons, suitable over dark app content.
    Light,
    /// Render dark bar icons, suitable over light app content.
    ///
    /// Maps to Android's light-appearance flag (`APPEARANCE_LIGHT_*` /
    /// `SYSTEM_UI_FLAG_LIGHT_*`), which instructs the system to draw dark icons.
    Dark,
}

/// Icon contrast policy for Android's transparent status bar and navigation bar.
///
/// Defaults to [`SystemBarIcons::Auto`] for both bars, matching the system night/light setting.
/// Independent of [`SystemBarsMode`] (showing, hiding, or using immersive bars).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SystemBarsAppearance {
    /// Icon contrast policy for the top status bar.
    pub status_bar: SystemBarIcons,
    /// Icon contrast policy for the bottom or side navigation bar.
    pub navigation_bar: SystemBarIcons,
}

impl SystemBarsAppearance {
    /// Automatic icon contrast for both bars (follows the system night/light setting).
    pub const AUTO: Self = Self {
        status_bar: SystemBarIcons::Auto,
        navigation_bar: SystemBarIcons::Auto,
    };

    /// Creates an appearance policy with independent choices for each bar.
    pub const fn new(status_bar: SystemBarIcons, navigation_bar: SystemBarIcons) -> Self {
        Self { status_bar, navigation_bar }
    }

    /// Creates an appearance policy applying the same icon contrast choice to both bars.
    pub const fn both(icons: SystemBarIcons) -> Self {
        Self { status_bar: icons, navigation_bar: icons }
    }

    /// Returns a copy with the status bar icon contrast policy updated.
    pub const fn with_status_bar(mut self, status_bar: SystemBarIcons) -> Self {
        self.status_bar = status_bar;
        self
    }

    /// Returns a copy with the navigation bar icon contrast policy updated.
    pub const fn with_navigation_bar(mut self, navigation_bar: SystemBarIcons) -> Self {
        self.navigation_bar = navigation_bar;
        self
    }
}

thread_local! {
    static ORIENTATION: Cell<ScreenOrientation> = const { Cell::new(ScreenOrientation::Auto) };
    static BARS: Cell<SystemBarsMode> = const { Cell::new(SystemBarsMode::Normal) };
    static BARS_APPEARANCE: Cell<SystemBarsAppearance> = const { Cell::new(SystemBarsAppearance::AUTO) };
}

/// Returns the orientation last requested on this UI thread, not the observed device orientation.
pub fn screen_orientation() -> ScreenOrientation { ORIENTATION.with(Cell::get) }

/// Returns the system bars mode last requested on this UI thread.
pub fn system_bars() -> SystemBarsMode { BARS.with(Cell::get) }

/// Returns the system bars icon appearance policy last requested on this UI thread.
pub fn system_bars_appearance() -> SystemBarsAppearance { BARS_APPEARANCE.with(Cell::get) }

#[cfg(any(target_os = "android", test))]
pub(crate) const fn encode_bar_icons(icons: SystemBarIcons) -> i32 {
    match icons {
        SystemBarIcons::Auto => 0,
        SystemBarIcons::Light => 1,
        SystemBarIcons::Dark => 2,
    }
}

#[cfg(any(target_os = "android", test))]
pub(crate) const fn decode_bar_icons(code: i32) -> SystemBarIcons {
    match code {
        1 => SystemBarIcons::Light,
        2 => SystemBarIcons::Dark,
        _ => SystemBarIcons::Auto,
    }
}

#[cfg(any(target_os = "android", test))]
pub(crate) fn restore_bars_appearance(status_bar: i32, navigation_bar: i32) {
    BARS_APPEARANCE.set(SystemBarsAppearance::new(
        decode_bar_icons(status_bar),
        decode_bar_icons(navigation_bar),
    ));
}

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
        if !headless() {
            #[cfg(target_os = "android")]
            crate::platform::android::system_api::set_screen_orientation(orientation);
            #[cfg(target_arch = "wasm32")]
            web::apply_orientation(orientation);
        }
    }

    /// Shows or hides Android system bars. On web, `Hidden` and `Immersive` both request
    /// fullscreen; call from a user gesture. Other targets record the request only. Read it with
    /// [`system_bars`].
    pub fn set_system_bars(&mut self, mode: SystemBarsMode) {
        BARS.set(mode);
        if !headless() {
            #[cfg(target_os = "android")]
            crate::platform::android::system_api::set_system_bars(mode);
            #[cfg(target_arch = "wasm32")]
            web::apply_bars(mode);
        }
    }

    /// Sets the icon contrast policy for Android's transparent status and navigation bars,
    /// independently of [`Self::set_system_bars`] and the OS light/dark theme.
    ///
    /// Pass [`SystemBarsAppearance::AUTO`] (or [`SystemBarsAppearance::default`]) to restore
    /// automatic OS-theme-following icon contrast. Desktop, iOS, and web targets record the
    /// request only; Android applies it on the UI thread and retains it across configuration
    /// changes, rotation, immersive return, and activity recreation. Read the last requested
    /// policy with [`system_bars_appearance`].
    pub fn set_system_bars_appearance(&mut self, appearance: SystemBarsAppearance) {
        if BARS_APPEARANCE.with(Cell::get) == appearance {
            return;
        }
        BARS_APPEARANCE.set(appearance);
        if !headless() {
            #[cfg(target_os = "android")]
            crate::platform::android::system_api::set_system_bars_appearance(appearance);
        }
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
