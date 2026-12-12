//! Resolved on the native settings worker. Painting only reads the cache.
use super::SystemAccent;
use crate::Color;
use std::sync::Mutex;
use windows::UI::ViewManagement::{UIColorType, UISettings};

static CURRENT: Mutex<SystemAccent> = Mutex::new(SystemAccent::DEFAULT);

pub(super) fn current() -> SystemAccent {
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner())
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    let decode = |n| crate::color::srgb_decode(f32::from(n) / 255.0);
    Color { r: decode(r), g: decode(g), b: decode(b), a: 1.0 }
}

fn decode_palette(palette: &[u8]) -> Option<SystemAccent> {
    // Explorer stores eight RGB swatches with a padding byte after each. Use the
    // AccentDark1 and AccentLight2 entries, the same tones as the UISettings brushes.
    let palette: &[u8; 32] = palette.try_into().ok()?;
    let light = rgb(palette[16], palette[17], palette[18]);
    let dark = rgb(palette[4], palette[5], palette[6]);
    Some(SystemAccent::new(light, dark))
}

fn applied_palette() -> Option<SystemAccent> {
    let accent = windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent")
        .ok()?;
    let palette = accent.get_value("AccentPalette").ok()?;
    if palette.ty() != windows_registry::Type::Bytes { return None; }
    decode_palette(&palette)
}

fn ui_settings_brushes(settings: &UISettings) -> Option<SystemAccent> {
    let brush = |kind| {
        let value = settings.GetColorValue(kind).ok()?;
        Some(rgb(value.R, value.G, value.B))
    };
    Some(SystemAccent::new(brush(UIColorType::AccentDark1)?, brush(UIColorType::AccentLight2)?))
}

pub(in crate::platform) fn refresh(settings: &UISettings) -> bool {
    // UISettings can still return the previous color after the Windows Settings swatch
    // changes. Read the applied palette here on the worker, with UISettings as fallback.
    let Some(next) = applied_palette().or_else(|| ui_settings_brushes(settings)) else { return false };
    let mut current = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    let changed = *current != next;
    *current = next;
    changed
}

#[cfg(test)]
#[path = "windows_accent_tests.rs"]
mod tests;
