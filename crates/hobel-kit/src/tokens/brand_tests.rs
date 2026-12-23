use super::*;

const HUES: [f32; 12] = [0.0, 25.0, 50.0, 80.0, 105.0, 130.0, 152.0, 185.0, 230.0, 262.0, 305.0, 350.0];

#[test]
fn every_hue_keeps_text_and_buttons_readable() {
    for hue in HUES {
        for dark in [false, true] {
            for touch in [false, true] {
                let c = Brand::new(hue).tint(2.0).kit_for(dark, touch).c;
                for (what, ink, fill, floor) in [
                    ("text", c.text_base, c.bg_base, 7.0),
                    ("text on a card", c.text_base, c.layer_01, 7.0),
                    ("muted", c.text_muted, c.bg_base, 4.5),
                    ("muted on a card", c.text_muted, c.layer_01, 4.5),
                    ("muted on a selected row", c.text_muted, crate::over(c.pressed, c.layer_01), 4.5),
                    ("muted on a selected row outside a card", c.text_muted, crate::over(c.pressed, c.bg_base), 4.5),
                    ("link", c.text_accent, c.bg_base, 4.5),
                    ("primary button", c.submit_fg, c.bg_icon_button_contrast, 4.5),
                ] {
                    let got = contrast(ink, fill);
                    assert!(got >= floor, "{what} at hue {hue}, dark {dark}: {got:.2} < {floor}");
                }
            }
        }
    }
}

#[test]
fn touch_grows_type_and_targets_and_compact_shrinks_only_the_desktop() {
    let brand = Brand::new(262.0);
    let (desk, phone) = (brand.kit_for(false, false), brand.kit_for(false, true));
    assert!(phone.ty.body.size > desk.ty.body.size);
    assert!(phone.button_metrics(crate::ControlSize::Regular).height >= 44.0);
    let dense = brand.compact();
    assert!(dense.kit_for(false, false).button_metrics(crate::ControlSize::Regular).height < 36.0);
    assert_eq!(dense.kit_for(false, true).ty.body.size, phone.ty.body.size);
}

#[test]
fn a_larger_system_text_size_grows_type_and_the_controls_around_it() {
    let brand = Brand::new(262.0);
    let (normal, large) = (brand.build(false, true, 1.0), brand.build(false, true, 2.0));
    assert_eq!(large.ty.body.size, normal.ty.body.size * 2.0);
    let height = |k: &Kit| k.button_metrics(crate::ControlSize::Regular).height;
    assert!(height(&large) >= large.ty.ui.line_px() + 8.0, "a button holds its label: {}", height(&large));
    assert!(large.ty.title().size < 48.0, "a screen title still fits a phone: {}", large.ty.title().size);
}
