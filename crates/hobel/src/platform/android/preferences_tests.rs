use super::{accent_from_argb, sanitize_font_scale};
use crate::SystemAccent;

#[test]
fn decodes_material_palette_from_argb_into_linear_srgb() {
    let accents = accent_from_argb(0xff38_5c92, 0x809c_bef5);
    assert_eq!(accents.accent(false).hex(), "#385c92ff");
    assert_eq!(accents.accent(true).hex(), "#9cbef580");
    assert!((accents.accent(false).b - 0.287_44).abs() < 0.000_1);
    assert_eq!(accents.focus(true).hex(), "#9cbef540");
}

#[test]
fn a_single_theme_accent_applies_to_both_modes_including_opaque_white() {
    let accent = accent_from_argb(-1, 0xffff_ffff);
    assert_eq!(accent.accent(false), crate::Color::WHITE);
    assert_eq!(accent.accent(true), crate::Color::WHITE);
    assert_eq!(accent_from_argb(-1, -1), SystemAccent::DEFAULT);
}

#[test]
fn invalid_font_scales_restore_default_and_finite_values_clamp() {
    for invalid in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(sanitize_font_scale(invalid), 1.0);
    }
    assert_eq!(sanitize_font_scale(0.1), 0.25);
    assert_eq!(sanitize_font_scale(1.5), 1.5);
    assert_eq!(sanitize_font_scale(6.0), 5.0);
}
