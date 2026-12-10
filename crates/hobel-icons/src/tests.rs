use std::collections::HashSet;

use hobel_text::icon::icon_coverage;

use crate::{ALL, CHECK, HOME, PLAY, SEARCH, SETTINGS};

#[test]
fn every_icon_has_unique_metadata_and_rasterizes_non_empty() {
    assert!(
        (160..=220).contains(&ALL.len()),
        "expected 160..=220 curated icons, got {}",
        ALL.len()
    );

    let mut names = HashSet::with_capacity(ALL.len());
    for icon in ALL {
        assert!(!icon.name.is_empty(), "icon name must not be empty");
        assert!(
            names.insert(icon.name),
            "duplicate icon name: {}",
            icon.name
        );
        assert_eq!(
            icon.view_box(),
            Some([0.0, 0.0, 24.0, 24.0]),
            "icon {} must have 24x24 viewBox",
            icon.name
        );
        assert!(
            !icon.body.trim().is_empty(),
            "icon {} has empty body",
            icon.name
        );

        let cov = icon_coverage(icon, 24);
        assert_eq!(
            cov.len(),
            24 * 24,
            "icon {} coverage buffer size mismatch",
            icon.name
        );
        let lit_pixels = cov.iter().filter(|&&alpha| alpha > 0).count();
        assert!(
            lit_pixels > 0,
            "icon {} rasterized to empty coverage at 24px",
            icon.name
        );
        assert!(
            lit_pixels < 24 * 24,
            "icon {} filled entire 24px canvas unexpectedly",
            icon.name
        );
    }
}

#[test]
fn representative_icons_rasterize_cleanly_at_multiple_sizes() {
    for icon in [&HOME, &PLAY, &SEARCH, &SETTINGS, &CHECK] {
        for px in [16u32, 24, 48] {
            let cov = icon_coverage(icon, px);
            assert_eq!(cov.len(), (px * px) as usize);
            let lit = cov.iter().filter(|&&a| a > 0).count();
            assert!(lit > 0, "icon {} empty at {px}px", icon.name);
            assert!(
                lit < (px * px) as usize,
                "icon {} saturated at {px}px",
                icon.name
            );
        }
    }
}
