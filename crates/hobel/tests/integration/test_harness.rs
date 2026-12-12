use hobel::test::{A11yIssueKind, A11yPolicy, TestApp, PHONE_SAFE_AREA, PHONE_SIZE, TABLET_SIZE};
use hobel::tok::TextStyle;
use hobel::{col, el, text, text_input, App, AppSpec, Color, Cx, Drag, El, Key, Phase, TextEdit};

#[derive(Default)]
struct HarnessState {
    taps: usize,
    back_count: usize,
    drag_distance: f32,
    drag_start_x: f32,
    input: TextEdit,
}

fn harness_view(s: &HarnessState, cx: &mut Cx<HarnessState>) -> El {
    let _ = (cx.safe_area(), cx.keyboard_inset(), cx.touch_controls());
    let btn_size = if cx.touch_controls() { 48.0 } else { 32.0 };
    col()
        .w_full()
        .h_full()
        .fill(Color {
            r: 0.1,
            g: 0.12,
            b: 0.16,
            a: 1.0,
        })
        .gap(12.0)
        .padding(16.0)
        .on_escape(|st: &mut HarnessState, _| st.back_count += 1)
        .child(
            text(format!("Taps: {}", s.taps))
                .key("counter")
                .color(Color::WHITE),
        )
        .child(
            el().key("tap_btn")
                .role("button")
                .label("Increment")
                .focusable(true)
                .size(120.0, btn_size)
                .fill(Color {
                    r: 0.2,
                    g: 0.5,
                    b: 0.9,
                    a: 1.0,
                })
                .on_press(|st: &mut HarnessState| st.taps += 1)
                .child(text("Tap me").color(Color::WHITE)),
        )
        .child(
            el().key("drag_pad")
                .size(160.0, 60.0)
                .fill(Color {
                    r: 0.25,
                    g: 0.28,
                    b: 0.35,
                    a: 1.0,
                })
                .on_drag(|st: &mut HarnessState, d: &mut Drag, _| match d.phase {
                    Phase::Down => st.drag_start_x = d.x,
                    Phase::Up => st.drag_distance = d.x - st.drag_start_x,
                    Phase::Move => {}
                }),
        )
        .child(
            text_input(&s.input, TextStyle::new(14.0, 400.0))
                .key("note_input")
                .label("Note")
                .size(200.0, btn_size)
                .on_edit(|st: &mut HarnessState| &mut st.input),
        )
}

#[test]
fn test_harness_queries_interactions_and_mobile_presets() {
    let mut app = TestApp::phone(HarnessState::default(), harness_view);
    assert_eq!(app.runtime().window_viewport(), PHONE_SIZE);
    assert!(app.runtime().touch_controls());

    assert!(app.find_key("tap_btn").is_some());
    assert!(app.find_text("Tap me").is_some());
    assert_eq!(app.find_role("button").len(), 1);
    assert!(!app.elements().is_empty());

    app.tap_key("tap_btn");
    assert_eq!(app.state().taps, 1);

    app.tap_text("Tap me");
    assert_eq!(app.state().taps, 2);

    let pad = app.key("drag_pad");
    let from = (pad.rect[0] + 10.0, pad.rect[1] + 20.0);
    let to = (pad.rect[0] + 90.0, pad.rect[1] + 20.0);
    app.drag(from, to, 4);
    assert!(
        (app.state().drag_distance - 80.0).abs() < 2.0,
        "expected ~80 pt drag, got {}",
        app.state().drag_distance
    );

    app.tap_key("note_input");
    app.type_text("hello");
    assert_eq!(app.state().input.text, "hello");

    app.press_key(Key::Backspace);
    assert_eq!(app.state().input.text, "hell");

    app.press_back();
    assert_eq!(app.state().back_count, 1);

    app.settle();
    app.assert_a11y_guidelines();

    let tablet = TestApp::tablet(HarnessState::default(), harness_view)
        .dark(false)
        .keyboard_inset(300.0);
    assert_eq!(tablet.runtime().window_viewport(), TABLET_SIZE);
    assert!(tablet.runtime().touch_controls());
    tablet.assert_a11y_guidelines();
}

#[test]
fn test_harness_from_app_and_safe_area() {
    fn view(_: &HarnessState, cx: &mut Cx<HarnessState>) -> El {
        let sa = cx.safe_area();
        let kb = cx.keyboard_inset();
        text(format!("{:.0},{:.0},{:.0}", sa[0], sa[2], kb)).key("metrics")
    }
    let spec = AppSpec::new("Harness", (320.0, 240.0), HarnessState::default, view);
    let mut app = TestApp::from_app(App::new(spec))
        .safe_area(PHONE_SAFE_AREA)
        .keyboard_inset(280.0);
    assert_eq!(app.key("metrics").text.as_deref(), Some("47,34,280"));
    app.set_keyboard_inset(0.0);
    assert_eq!(app.key("metrics").text.as_deref(), Some("47,34,0"));
}

#[test]
fn test_harness_a11y_guidelines_detects_missing_name_and_small_touch_target() {
    fn bad_view(_: &(), _: &mut Cx<()>) -> El {
        col()
            .w_full()
            .h_full()
            .child(el().key("unnamed").role("button").size(48.0, 48.0))
            .child(
                el().key("tiny")
                    .role("button")
                    .label("Tiny")
                    .size(28.0, 28.0),
            )
    }

    let desktop = TestApp::new((320.0, 240.0), (), bad_view);
    let desktop_issues = desktop.a11y_issues();
    assert!(
        desktop_issues
            .iter()
            .any(|i| i.key.as_deref() == Some("unnamed") && i.kind == A11yIssueKind::MissingName),
        "expected MissingName for unnamed button: {desktop_issues:?}"
    );
    assert!(
        !desktop_issues
            .iter()
            .any(|i| matches!(i.kind, A11yIssueKind::TouchTargetTooSmall { .. })),
        "desktop hover mode should not enforce touch target size: {desktop_issues:?}"
    );

    let phone = TestApp::phone((), bad_view);
    let phone_issues = phone.a11y_issues();
    assert!(
        phone_issues.iter().any(|i| i.key.as_deref() == Some("tiny")
            && matches!(i.kind, A11yIssueKind::TouchTargetTooSmall { .. })),
        "expected TouchTargetTooSmall for tiny button in phone mode: {phone_issues:?}"
    );

    let relaxed = phone.a11y_issues_with(&A11yPolicy {
        require_names: false,
        min_touch_target: 24.0,
    });
    assert!(
        relaxed.is_empty(),
        "relaxed policy should pass: {relaxed:?}"
    );
}

#[test]
fn test_harness_golden_png_render_and_compare() {
    fn card_view(_: &(), _: &mut Cx<()>) -> El {
        col()
            .w_full()
            .h_full()
            .fill(Color {
                r: 0.12,
                g: 0.14,
                b: 0.18,
                a: 1.0,
            })
            .padding(12.0)
            .child(el().key("box").size(80.0, 40.0).radius(8.0).fill(Color {
                r: 0.2,
                g: 0.6,
                b: 0.9,
                a: 1.0,
            }))
    }

    let mut app = TestApp::new((120.0, 80.0), (), card_view).scale(1.0);
    let png = app.render_png_bytes().expect("CPU render PNG");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));

    let dir = std::env::temp_dir().join(format!("hobel-test-harness-golden-{}", std::process::id()));
    let golden = dir.join("card.png");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&golden, &png).unwrap();

    app.assert_golden_png(&golden);

    std::fs::remove_dir_all(&dir).unwrap();
}
