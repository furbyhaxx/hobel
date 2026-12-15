use super::{accent_from_argb, sanitize_font_scale};
use crate::SystemAccent;

#[test]
fn dynamic_palette_decodes_signed_argb_by_appearance_and_role() {
    let [light, dark] = super::dynamic_palette(std::array::from_fn(|i| (0xff00_0000_u32 + i as u32) as i32));
    assert_eq!(light.primary.hex(), "#000000ff");
    assert_eq!(light.on_surface_variant.hex(), "#000005ff");
    assert_eq!(dark.secondary.hex(), "#000007ff");
    assert_eq!(dark.tertiary.hex(), "#000008ff");
    assert_eq!(dark.surface.hex(), "#000009ff");
    assert_eq!(dark.on_surface.hex(), "#00000aff");
}

#[test]
fn dynamic_palette_updates_even_when_the_accent_does_not_change() {
    use crate::platform::android::machine::{Effect, Event, State, step};

    let mut state = State::default();
    let mut prefs = super::Preferences::default();
    for palette in [Some([-1; 12]), None] {
        prefs.dynamic_palette = palette;
        let change = || Event::AccentChanged(prefs.accent, palette);
        assert_eq!(step(&mut state, change()).into_iter().collect::<Vec<_>>(), [Effect::SetPreferences(prefs)]);
        assert_eq!(step(&mut state, change()).into_iter().count(), 0);
    }
}

#[test]
fn display_features_reach_new_and_running_android_pages() {
    use crate::open_url::incoming::Inbox;
    use crate::platform::android::stack::PageStack;
    use crate::{App, AppSpec, FoldPosture, WindowSpec, el};
    use std::sync::{Arc, Mutex};

    static INBOX: Inbox = Inbox::new();
    let mut stack = PageStack::new(Arc::new(|| {}), &INBOX);
    let book = || super::display_features(&[360, 0, 360, 1600, 1, 2], 2.0);
    assert!(stack.set_display_features(book()));
    type Seen = Arc<Mutex<Option<FoldPosture>>>;
    let seen = Seen::default();
    let observed = seen.clone();
    let app = App::new(AppSpec::new("Fold", (360.0, 800.0), Seen::default, |s, cx| {
        *s.lock().unwrap() = cx.fold_posture();
        el()
    })).init(move || observed);
    stack.set_initial(vec![WindowSpec::from_app("main", app).into()]);
    stack.step_top_frame(0.0);
    assert_eq!(*seen.lock().unwrap(), Some(FoldPosture::HalfOpened));
    assert!(!stack.set_display_features(book()));
    assert!(stack.set_display_features(Vec::new()));
    stack.step_top_frame(0.0);
    assert_eq!(*seen.lock().unwrap(), None);
}

#[test]
fn display_features_convert_physical_hinges_and_zero_width_creases() {
    use crate::{DisplayFeature, FoldOrientation, FoldPosture, Rect};
    let folds = super::display_features(&[
        800, 0, 840, 1640, 2, 1,
        0, 800, 1640, 800, 1, 2,
        900, 0, 900, 1640, 1, 1,
        0, 100, 1640, 100, 1, 3,
    ], 2.0);
    assert_eq!(folds, [
        DisplayFeature {
            bounds: Rect::new(400.0, 0.0, 20.0, 820.0),
            orientation: FoldOrientation::Vertical,
            posture: FoldPosture::Flat, is_separating: true, occludes: true,
        },
        DisplayFeature {
            bounds: Rect::new(0.0, 400.0, 820.0, 0.0),
            orientation: FoldOrientation::Horizontal,
            posture: FoldPosture::HalfOpened, is_separating: true, occludes: false,
        },
        DisplayFeature {
            bounds: Rect::new(450.0, 0.0, 0.0, 820.0),
            orientation: FoldOrientation::Vertical,
            posture: FoldPosture::Flat, is_separating: false, occludes: false,
        },
    ]);
}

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
