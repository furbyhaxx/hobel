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
fn snapshot_distinguishes_coverage_edges_and_unknown_paint()
-> Result<(), Box<dyn std::error::Error>> {
    let mut label = ElementInfo {
        text: Some("Label".into()),
        inspected_ink: Some(hobel::InspectedInk {
            bounds: [0., 0., 100., 1.],
            ..Default::default()
        }),
        ..ElementInfo::default()
    };
    let white = [255, 255, 255, 255];
    let mut samples = Samples::new(
        100,
        1,
        white.repeat(100),
        [0, 0, 0, 255].repeat(100),
        white.repeat(100),
    );
    samples.ink[..4].copy_from_slice(&[249, 249, 249, 255]);
    assert_eq!(
        samples
            .contrast(&label, &mut [0; 2])
            .ok_or("missing contrast")?
            .ratio,
        Some(21.)
    );
    label.inspected_ink = Some(hobel::InspectedInk {
        bounds: [0.25, 0., 25., 1.],
        ..Default::default()
    });
    assert_eq!(
        samples
            .contrast(&label, &mut [0; 2])
            .ok_or("fractional edge")?
            .ratio,
        Some(21.)
    );
    label.inspected_ink = Some(hobel::InspectedInk {
        bounds: [0., 0., 100., 1.],
        ..Default::default()
    });
    samples.ink[4..20].copy_from_slice(&[238, 238, 238, 255].repeat(4));
    assert_eq!(
        samples
            .contrast(&label, &mut [0; 2])
            .ok_or("missing band")?
            .foreground
            .map(hex)
            .as_deref(),
        Some("#eeeeee")
    );
    samples.ink[..200].copy_from_slice(&white.repeat(50));
    assert_eq!(
        samples
            .contrast(&label, &mut [0; 2])
            .ok_or("partly covered")?
            .ratio,
        Some(21.)
    );
    label.inspected_ink = Some(hobel::InspectedInk {
        bounds: [0., 0., 50., 1.],
        ..Default::default()
    });
    assert!(samples.contrast(&label, &mut [0; 2]).is_none());
    samples.marker[..200].fill(0);
    assert!(
        samples
            .contrast(&label, &mut [0; 2])
            .and_then(|p| p.issue())
            .is_some_and(|m| m.contains("cannot be seen"))
    );
    samples.background.fill(0);
    let pair = samples
        .contrast(&label, &mut [0; 2])
        .ok_or("unresolved background")?;
    assert_eq!(
        pair.issue().as_deref(),
        Some("text contrast unknown (text #ffffff, background unknown)")
    );
    label.inspected_ink = None;
    assert!(samples.contrast(&label, &mut [0; 2]).is_none());
    Ok(())
}

#[test]
fn snapshot_samples_actual_layers_siblings_materials_and_clips()
-> Result<(), Box<dyn std::error::Error>> {
    use hobel::render::{OFFSCREEN_FORMAT, Offscreen, Renderer};
    use hobel::{Cx, El, Env, Runtime, ScrollSpec, SystemMaterial, col, el, text};
    fn view(blue: &Color, _: &mut Cx<Color>) -> El {
        let strip = |y| el().absolute(0., y).size(220., 30.);
        let label = |name: &'static str| text(name).key(name).color(Color::WHITE);
        el().size(240., 440.)
            .fill(Color::WHITE)
            .child(
                strip(0.)
                    .fill(*blue)
                    .layer_opacity(0.5)
                    .child(label("Group")),
            )
            .child(strip(30.).fill(Color::BLACK))
            .child(label("Sibling").absolute(0., 30.))
            .child(strip(60.).fill(Color::BLACK).child(label("Scrim")))
            .child(strip(60.).fill(Color::BLACK.alpha(0.5)))
            .child(
                strip(90.)
                    .system_material(SystemMaterial::Glass)
                    .child(label("Material")),
            )
            .child(
                strip(120.).w(16.).fill(Color::BLACK).child(
                    text("Overflow")
                        .key("Overflow")
                        .color(Color {
                            r: 0.75,
                            g: 0.75,
                            b: 0.75,
                            a: 1.,
                        })
                        .absolute(0., 0.)
                        .w(130.),
                ),
            )
            .child(strip(150.).fill(Color::BLACK).child(label("Covered")))
            .child(strip(150.).fill(Color::WHITE))
            .child(
                col()
                    .absolute(0., 180.)
                    .size(220., 30.)
                    .scroll(ScrollSpec::default())
                    .child(
                        el().size(200., 110.)
                            .child(label("Scrolled").absolute(0., 60.)),
                    ),
            )
            .child(strip(220.).fill(Color::BLACK).child(label("Partial")))
            .child(strip(220.).w(15.).fill(Color::WHITE))
            .child(strip(250.).fill(Color::BLACK))
            .child(strip(250.).w(25.).fill(Color::WHITE))
            .child(label("Matching").absolute(0., 250.))
            .child(
                strip(280.).fill(Color::BLACK).child(
                    label("Truncated text that overflows")
                        .w(100.)
                        .truncate_fade(),
                ),
            )
            .child(strip(310.).fill(Color::BLACK))
            .child(label("Under").absolute(0., 310.))
            .child(label("Overlapping").absolute(0., 310.))
            .child(strip(340.).blur(3.).child(label("Blurred")))
            .child(strip(370.).rotate(0.2).child(label("Turned")))
            .child(strip(400.).child(label("Behind")))
            .child(strip(400.).backdrop_blur(3.))
    }
    let (gpu, mut renderer) =
        Renderer::for_offscreen(hobel::wgpu::Features::empty(), OFFSCREEN_FORMAT)?;
    let mut rt = Runtime::new(
        hobel::color::hex("#2563eb").ok_or("invalid blue")?,
        view,
        (240., 440.),
        Env::new(false, 1.25),
    );
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.);
    let target = Offscreen::new(&gpu.device, 300, 550);
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    let picture = target.read(&gpu.device);
    let mut samples = Samples::capture(&gpu, &mut renderer, &target, &mut rt);
    let nodes = rt.elements();
    let mut results = samples.measure(&nodes);
    let mut sample = |key: &str| {
        nodes
            .iter()
            .position(|n| n.key.as_deref() == Some(key))
            .and_then(|i| results[i].take())
    };
    let group = sample("Group").ok_or("missing group")?;
    assert!(
        group.ratio.is_some_and(|r| (r - 2.13).abs() < 0.04),
        "{:?}",
        group.issue()
    );
    let on_strip = |y: usize, colour: Option<Color>| {
        colour.is_some_and(|c| {
            let offset = (y * 300 + 200) * 4;
            [c.r, c.g, c.b]
                .into_iter()
                .zip(&picture[offset..])
                .all(|(channel, byte)| {
                    let encoded = (hobel::color::srgb_encode(channel) * 255.).round() as u8;
                    encoded.abs_diff(*byte) <= 1
                })
        })
    };
    assert!(on_strip(10, group.background));
    assert_eq!(sample("Sibling").and_then(|p| p.ratio), Some(21.));
    let scrim = sample("Scrim").ok_or("missing scrim")?;
    assert!(
        scrim.ratio.is_some_and(|r| (5.1..5.4).contains(&r)),
        "{:?}",
        scrim.issue()
    );
    let material = sample("Material").ok_or("missing material")?;
    assert!(on_strip(125, material.background));
    assert!(material.ratio.is_some_and(|r| r < 1.1));
    assert_eq!(
        sample("Overflow").and_then(|p| p.background),
        Some(Color::WHITE)
    );
    assert!(sample("Covered").is_none());
    assert!(sample("Under").is_none());
    assert_eq!(sample("Overlapping").and_then(|p| p.ratio), Some(21.));
    assert_eq!(
        sample("Truncated text that overflows").and_then(|p| p.ratio),
        Some(21.)
    );
    assert!(
        sample("Matching")
            .and_then(|p| p.issue())
            .is_some_and(|m| m.contains("cannot be seen"))
    );
    assert!(nodes.iter().any(|n| n.key.as_deref() == Some("Scrolled")));
    assert!(sample("Scrolled").is_none());
    assert_eq!(sample("Partial").and_then(|p| p.ratio), Some(21.));
    for key in ["Blurred", "Turned", "Behind"] {
        assert!(nodes.iter().any(|n| n.key.as_deref() == Some(key)));
        assert!(sample(key).is_none(), "{key}");
    }
    Ok(())
}
