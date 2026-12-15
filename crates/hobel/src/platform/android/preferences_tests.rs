use super::{accent_from_argb, sanitize_font_scale};
use crate::SystemAccent;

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
