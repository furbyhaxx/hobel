//! The device a [`super::PreviewSurface`] renders as: size, pixel ratio, platform, appearance,
//! text size, and safe-area insets.

use serde::{Deserialize, Serialize};

/// The kind of device a surface stands in for; scripts read it from `preview.viewport()`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewportPlatform {
    /// A desktop or laptop window.
    #[default]
    Desktop,
    /// A tablet.
    Tablet,
    /// A phone.
    Phone,
}

impl ViewportPlatform {
    /// Lowercase id handed to scripts (`desktop`, `tablet`, `phone`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Desktop => "desktop",
            Self::Tablet => "tablet",
            Self::Phone => "phone",
        }
    }
}

/// The device a surface renders as.
///
/// The surface lays its content out at `w` × `h` points, resolves its theme for `dark`, scales
/// the built-in widgets' type ramp by `text_scale`, and insets its content by `safe_area`
/// (`[top, right, bottom, left]`). `scale` is the pixel ratio the design targets: on screen the
/// host window's own ratio applies; scripts read it from `preview.device()` and offscreen
/// snapshots render at it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Viewport {
    /// Width in points.
    pub w: f32,
    /// Height in points.
    pub h: f32,
    /// Device pixel ratio.
    pub scale: f32,
    /// Device kind.
    pub platform: ViewportPlatform,
    /// Dark appearance.
    pub dark: bool,
    /// Text-size factor (`1.0` is the platform default).
    pub text_scale: f32,
    /// Safe-area insets `[top, right, bottom, left]` in points.
    pub safe_area: [f32; 4],
}

impl Viewport {
    /// A light desktop viewport of `w` × `h` points at pixel ratio 1.
    pub const fn new(w: f32, h: f32) -> Self {
        Self {
            w,
            h,
            scale: 1.0,
            platform: ViewportPlatform::Desktop,
            dark: false,
            text_scale: 1.0,
            safe_area: [0.0; 4],
        }
    }

    /// A 1440 × 900 desktop window.
    pub const fn desktop() -> Self {
        Self::new(1440.0, 900.0)
    }

    /// A 390 × 844 @3 phone with its status bar and home indicator insets.
    pub const fn phone() -> Self {
        Self {
            scale: 3.0,
            platform: ViewportPlatform::Phone,
            safe_area: [47.0, 0.0, 34.0, 0.0],
            ..Self::new(390.0, 844.0)
        }
    }

    /// This viewport resized to `w` × `h` points.
    #[must_use]
    pub const fn size(mut self, w: f32, h: f32) -> Self {
        self.w = w;
        self.h = h;
        self
    }

    /// This viewport at pixel ratio `scale`.
    #[must_use]
    pub const fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// This viewport as a `platform` device.
    #[must_use]
    pub const fn platform(mut self, platform: ViewportPlatform) -> Self {
        self.platform = platform;
        self
    }

    /// This viewport in dark (`true`) or light appearance.
    #[must_use]
    pub const fn dark(mut self, dark: bool) -> Self {
        self.dark = dark;
        self
    }

    /// This viewport with text-size factor `text_scale`.
    #[must_use]
    pub const fn text_scale(mut self, text_scale: f32) -> Self {
        self.text_scale = text_scale;
        self
    }

    /// This viewport with safe-area insets `[top, right, bottom, left]`.
    #[must_use]
    pub const fn safe_area(mut self, insets: [f32; 4]) -> Self {
        self.safe_area = insets;
        self
    }
}

impl Default for Viewport {
    fn default() -> Self {
        Self::desktop()
    }
}
