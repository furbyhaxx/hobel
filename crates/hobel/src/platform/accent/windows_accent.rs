//! Resolved on the native settings worker. Painting only reads the cache.
use super::SystemAccent;
use crate::Color;
use std::sync::Mutex;
use windows::UI::ViewManagement::{UIColorType, UISettings};

static CURRENT: Mutex<SystemAccent> = Mutex::new(SystemAccent::DEFAULT);

pub(super) fn current() -> SystemAccent {
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner())
}

pub(in crate::platform) fn refresh(settings: &UISettings) -> bool {
    let brush = |kind| {
        let value = settings.GetColorValue(kind).ok()?;
        let channel = |n| crate::color::srgb_decode(f32::from(n) / 255.0);
        Some(Color { r: channel(value.R), g: channel(value.G), b: channel(value.B), a: 1.0 })
    };
    let (Some(light), Some(dark)) = (brush(UIColorType::AccentDark1), brush(UIColorType::AccentLight2)) else { return false };
    let next = SystemAccent::new(light, dark);
    let mut current = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    let changed = *current != next;
    *current = next;
    changed
}
