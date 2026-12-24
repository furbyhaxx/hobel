use super::*;

#[test]
fn snapshot_uses_the_unrounded_aa_boundary() {
    let pair = |gray| {
        Contrast::new(
            Some(Color::BLACK),
            Some(Color {
                r: gray,
                g: gray,
                b: gray,
                a: 1.0,
            }),
        )
    };
    let boundary = pair(0.175);
    assert_eq!(boundary.ratio, Some(4.5));
    assert!(boundary.issue().is_none());
    assert!(pair(0.17499).issue().is_some());
}

#[test]
fn snapshot_gradient_checks_only_the_label_and_finds_interior_crossings() -> Result<(), &'static str>
{
    let bounds = [0.0, 0.0, 100.0, 20.0];
    let mut label = ElementInfo {
        text: Some("Label".into()),
        text_color: hobel::color::hex("#777777"),
        text_rect: Some(bounds),
        rect: bounds,
        visible: bounds,
        ..ElementInfo::default()
    };
    let mut layer = ElementInfo {
        rect: bounds,
        backdrop: ElementBackdrop::Linear {
            angle: std::f32::consts::FRAC_PI_2,
            stops: vec![(0.0, Color::BLACK), (1.0, Color::WHITE)],
        },
        ..ElementInfo::default()
    };
    for radial in [false, true] {
        if radial {
            layer.backdrop = ElementBackdrop::Radial {
                center: [0.5, 0.5],
                radius: [50.0, 50.0],
                stops: vec![(0.0, Color::WHITE), (1.0, Color::BLACK)],
            };
        }
        let bg = Background::clear([0.0; 4]).paint(&layer);
        label.visible = bounds;
        let pair = bg.contrast(&label).ok_or("missing gradient contrast")?;
        assert!(pair.ratio.is_some_and(|r| r < 1.001));
        assert_eq!(pair.background.map(hex).as_deref(), Some("#777777"));
        label.visible = [0.0, 0.0, 0.1, 20.0];
        assert!(
            bg.contrast(&label)
                .ok_or("missing clipped contrast")?
                .issue()
                .is_none()
        );
    }
    Ok(())
}

#[test]
fn snapshot_unknown_backdrop_keeps_only_opaque_ink() -> Result<(), &'static str> {
    let mut label = ElementInfo {
        text: Some("Label".into()),
        text_color: Some(Color::WHITE),
        ..ElementInfo::default()
    };
    let layer = ElementInfo {
        backdrop: ElementBackdrop::Unknown,
        ..ElementInfo::default()
    };
    let bg = Background::clear([1.0; 4]).paint(&layer);
    let pair = bg.contrast(&label).ok_or("missing unresolved contrast")?;
    assert_eq!(pair.ratio, None);
    assert_eq!(
        pair.issue().as_deref(),
        Some("text contrast unknown (text #ffffff, background unknown)")
    );
    label.opacity = 0.5;
    assert!(
        bg.contrast(&label)
            .ok_or("missing faded contrast")?
            .foreground
            .is_none()
    );
    Ok(())
}
