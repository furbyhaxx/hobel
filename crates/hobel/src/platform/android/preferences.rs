//! Android accessibility preferences and Material accent conversion.

use crate::platform::text_scale;
use crate::{Color, SystemAccent};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Preferences {
    pub(crate) text_scale: f32,
    pub(crate) reduced_motion: bool,
    pub(crate) increased_contrast: bool,
    pub(crate) accent: SystemAccent,
    pub(crate) dynamic_palette: Option<[i32; 12]>,
    pub(crate) round_screen: bool,
    pub(crate) hardware_keyboard: bool,
}

impl Preferences {
    const DEFAULT: Self = Self {
        text_scale: text_scale::DEFAULT,
        reduced_motion: false,
        increased_contrast: false,
        accent: SystemAccent::DEFAULT,
        dynamic_palette: None,
        round_screen: false,
        hardware_keyboard: false,
    };

    pub(super) fn apply(self, core: &mut crate::runtime::RuntimeCore) {
        core.set_system_text_scale(text_scale::preset().unwrap_or(self.text_scale));
        core.set_system_reduced_motion(self.reduced_motion);
        core.set_system_increased_contrast(
            self.increased_contrast || crate::platform::preferences::increased_contrast_preset(),
        );
        core.set_system_accent(self.accent);
        core.set_dynamic_palette(self.dynamic_palette.map(dynamic_palette));
        core.set_round_screen(self.round_screen);
        core.set_has_hardware_keyboard(self.hardware_keyboard);
    }
}

impl Default for Preferences {
    fn default() -> Self {
        Self::DEFAULT
    }
}

pub(super) fn sanitize_font_scale(scale: f32) -> f32 {
    text_scale::sanitize(scale).unwrap_or(text_scale::DEFAULT)
}

/// Window Extensions reports physical edges followed by FoldingFeature type and state.
pub(super) fn display_features(values: &[i32], density: f32) -> Vec<crate::DisplayFeature> {
    use crate::{DisplayFeature, FoldOrientation, FoldPosture, Rect};
    values.chunks_exact(6).filter_map(|record| {
        let &[left, top, right, bottom, kind, state] = record else { return None };
        if left < 0 || top < 0 || right < left || bottom < top || (left == right && top == bottom) {
            return None;
        }
        let hinge = match kind {
            1 => false,
            2 => true,
            _ => return None,
        };
        let posture = match state {
            1 => FoldPosture::Flat,
            2 => FoldPosture::HalfOpened,
            _ => return None,
        };
        let dp = |px: i32| px as f32 / density;
        let bounds = Rect::from_edges(dp(left), dp(top), dp(right), dp(bottom));
        Some(DisplayFeature {
            bounds,
            orientation: if bounds.w > bounds.h { FoldOrientation::Horizontal } else { FoldOrientation::Vertical },
            posture,
            is_separating: hinge || posture == FoldPosture::HalfOpened,
            occludes: bounds.w > 0.0 && bounds.h > 0.0,
        })
    }).collect()
}

#[cfg(target_os = "android")]
static CURRENT: std::sync::Mutex<(bool, Preferences)> =
    std::sync::Mutex::new((true, Preferences::DEFAULT));

#[cfg(target_os = "android")]
pub(crate) fn current() -> (bool, Preferences) {
    *CURRENT.lock().unwrap_or_else(|err| err.into_inner())
}

#[cfg(target_os = "android")]
pub(super) fn store(dark: bool, prefs: Preferences) {
    *CURRENT.lock().unwrap_or_else(|err| err.into_inner()) = (dark, prefs);
}

fn dynamic_palette(values: [i32; 12]) -> [crate::DynamicPalette; 2] {
    [0, 6].map(|start| {
        let tone = |index: usize| decode_argb(values[start + index] as u32);
        crate::DynamicPalette {
            primary: tone(0),
            secondary: tone(1),
            tertiary: tone(2),
            surface: tone(3),
            on_surface: tone(4),
            on_surface_variant: tone(5),
        }
    })
}

/// JNI sends each unsigned 32-bit ARGB as a long; a negative value means the colour was unavailable.
pub(super) fn accent_from_argb(light: i64, dark: i64) -> SystemAccent {
    let color = |argb| u32::try_from(argb).ok().map(decode_argb);
    match (color(light), color(dark)) {
        (Some(light), Some(dark)) => SystemAccent::new(light, dark),
        (Some(color), None) | (None, Some(color)) => SystemAccent::new(color, color),
        (None, None) => SystemAccent::DEFAULT,
    }
}

fn decode_argb(argb: u32) -> Color {
    let [a, r, g, b] = argb.to_be_bytes();
    let decode = |c: u8| crate::color::srgb_decode(f32::from(c) / 255.0);
    Color {
        r: decode(r),
        g: decode(g),
        b: decode(b),
        a: f32::from(a) / 255.0,
    }
}

#[cfg(test)]
#[path = "preferences_tests.rs"]
mod tests;
