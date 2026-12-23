//! What makes the app look like itself. Change the look here, never in a screen.

use hobel::{oklch, Color, Icon};
use hobel_icons as icons;
use hobel_kit::{Brand, Corners, Kit};

use crate::model::Area;

pub const APP_NAME: &str = "Starter";
pub const APP_ID: &str = "dev.hobel.starter";
pub static APP_MARK: &Icon = &icons::SPROUT;

/// Hue in OKLCH degrees: 25 red, 50 orange, 80 amber, 152 green, 185 teal, 230 sky, 262 blue,
/// 285 indigo, 305 violet, 350 pink.
pub const BRAND: Brand = Brand::new(162.0).tint(1.4).corners(Corners::Round);

/// A category's own colour, readable on both appearances.
pub fn area_color(k: &Kit, area: Area) -> Color {
    let hue = match area {
        Area::Home => 45.0,
        Area::Work => 262.0,
        Area::Health => 15.0,
        Area::Fun => 305.0,
    };
    oklch(if k.dark { 0.78 } else { 0.55 }, 0.14, hue)
}

pub fn area_icon(area: Area) -> &'static Icon {
    match area {
        Area::Home => &icons::HOME,
        Area::Work => &icons::BRIEFCASE,
        Area::Health => &icons::HEART_PULSE,
        Area::Fun => &icons::PARTY_POPPER,
    }
}
