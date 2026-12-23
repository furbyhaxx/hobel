//! `El::hit_outset` through `TestApp`: what assistive technology is told, the touch-target and
//! overlap checks, and that nothing is drawn differently.

use hobel::test::{A11yIssueKind, TestApp};
use hobel::{Color, Cx, El, Key, ScrollSpec, col, el, row};

fn icon(key: &'static str, outset: f32) -> El {
    let icon = el().key(key).role("button").label(key).size(20.0, 20.0).on_press(|_: &mut ()| {});
    if outset > 0.0 { icon.hit_outset(outset) } else { icon }
}

fn bounds(app: &TestApp<()>, key: &str) -> [f64; 4] {
    let update = app.runtime().accessibility_tree();
    let (_, node) = update.nodes.iter().find(|(_, n)| n.author_id() == Some(key)).unwrap_or_else(|| panic!("{key}"));
    let Some(b) = node.bounds() else { panic!("{key} has no bounds") };
    [b.x0, b.y0, b.x1, b.y1]
}

#[test]
fn a_small_icon_with_an_outset_reports_its_hit_area_and_passes_the_touch_target_check() {
    fn plain(_: &(), _: &mut Cx<()>) -> El {
        col().w_full().h_full().padding(40.0).child(icon("icon", 0.0))
    }
    fn wide(_: &(), _: &mut Cx<()>) -> El {
        col().w_full().h_full().padding(40.0).child(icon("icon", 12.0))
    }
    let small = TestApp::phone((), plain);
    assert_eq!(bounds(&small, "icon"), [40.0, 40.0, 60.0, 60.0]);
    assert!(
        small.a11y_issues().iter().any(|i| matches!(i.kind, A11yIssueKind::TouchTargetTooSmall { .. })),
        "a 20 pt icon fails the 44 pt check: {:?}",
        small.a11y_issues()
    );

    let app = TestApp::phone((), wide);
    assert_eq!(bounds(&app, "icon"), [28.0, 28.0, 72.0, 72.0], "20 pt and 12 pt on each side");
    assert_eq!(app.a11y_issues(), [], "44 pt passes");
    // What the element reports as laid out is still its box.
    assert_eq!(app.key("icon").rect, [40.0, 40.0, 20.0, 20.0]);
}

#[test]
fn a_row_grows_its_hit_area_on_the_axes_that_need_it() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col().w_full().h_full().padding(40.0).child(
            el().key("row").role("button").label("row").size(300.0, 28.0).hit_outset_sides(0.0, 8.0, 0.0, 8.0).on_press(|_: &mut ()| {}),
        )
    }
    let app = TestApp::phone((), view);
    assert_eq!(bounds(&app, "row"), [40.0, 32.0, 340.0, 76.0]);
    assert_eq!(app.a11y_issues(), []);
}

#[test]
fn hit_areas_that_overlap_another_control_are_an_issue_of_their_own() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col().w_full().h_full().padding(40.0).gap(30.0)
            // Pitch 44: the areas touch and no more.
            .child(row().gap(24.0).child(icon("touching-a", 12.0)).child(icon("touching-b", 12.0)))
            // Pitch 36: the areas overlap by 8.
            .child(row().gap(16.0).child(icon("close-a", 12.0)).child(icon("close-b", 12.0)))
            // A plain 20 pt control 6 pt from an icon's box: the icon's area runs 6 pt over it.
            .child(row().gap(6.0).child(icon("wide", 12.0)).child(icon("plain", 0.0)))
            // A control inside a pressable row is not another control's.
            .child(
                row().key("card").role("button").label("card").size(200.0, 44.0).padding(12.0).on_press(|_: &mut ()| {})
                    .child(icon("inside", 12.0)),
            )
    }
    let app = TestApp::new((400.0, 400.0), (), view);
    let issues = app.a11y_issues_with(&hobel::test::A11yPolicy { require_names: true, min_touch_target: 0.0 });
    let overlaps: Vec<_> = issues
        .iter()
        .filter_map(|i| match &i.kind {
            A11yIssueKind::HitAreasOverlap { other, width, height } => Some((i.key.as_deref().unwrap(), other.as_deref(), *width, *height)),
            _ => None,
        })
        .collect();
    assert_eq!(
        overlaps,
        [("close-a", Some("close-b"), 8.0, 44.0), ("wide", Some("plain"), 6.0, 20.0)],
        "once per pair, on the element with the outset (the first when both have one): {issues:?}"
    );
    let shown = issues.iter().find(|i| i.key.as_deref() == Some("close-a")).unwrap().to_string();
    assert!(shown.contains("close-a") && shown.contains("close-b") && shown.contains("8.0x44.0"), "{shown}");
}

#[test]
fn a_floating_button_over_scrolling_rows_is_no_overlap() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        let rows = (0..30).map(|i| {
            row().key(format!("row-{i}")).w_full().h(60.0).justify_end().center_y().pr(20.0).child(
                el().key(format!("tick-{i}")).role("checkbox").label(format!("tick {i}")).size(20.0, 20.0).hit_outset(12.0).on_press(|_: &mut ()| {}),
            )
        });
        let list = col().key("list").w_full().h_full().scroll(ScrollSpec::default()).children(rows);
        let add = el().key("add").role("button").label("add").size(56.0, 56.0).on_press(|_: &mut ()| {});
        col().w_full().h_full().child(list).child(add.pin(None, None, Some(16.0), Some(16.0)))
    }
    assert_eq!(TestApp::phone((), view).a11y_issues(), []);
}

fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color { r, g, b, a: 1.0 }
}

fn scene(outset: f32) -> El {
    let button = |key: &'static str| {
        icon(key, outset).fill(rgb(0.2, 0.3, 0.8)).radius(6.0).hover_fill(rgb(0.8, 0.3, 0.2)).focusable(true).focus_ring_radius(6.0)
    };
    col().w_full().h_full().fill(rgb(0.1, 0.1, 0.12)).padding(40.0).gap(4.0)
        .child(button("a"))
        .child(button("b"))
        .child(el().key("under").size(60.0, 30.0).fill(Color::WHITE))
}

fn plain_scene(_: &(), _: &mut Cx<()>) -> El {
    scene(0.0)
}

fn wide_scene(_: &(), _: &mut Cx<()>) -> El {
    scene(12.0)
}

#[test]
fn nothing_is_drawn_differently() {
    let mut frames = Vec::new();
    for view in [plain_scene as fn(&(), &mut Cx<()>) -> El, wide_scene] {
        let mut app = TestApp::new((200.0, 200.0), (), view);
        // Hovered, focused by the keyboard: the states a hit area could be mistaken for.
        let hover = app.key("a").rect;
        app.runtime_mut().pointer_move(hover[0] + 5.0, hover[1] + 5.0);
        app.press_key(Key::Tab);
        app.settle();
        frames.push(app.render_rgba().expect("the CPU painter draws this"));
    }
    assert!(frames[0].2.iter().any(|&b| b != frames[0].2[0]), "the frame is not blank");
    assert!(frames[0].2 == frames[1].2, "the same pixels with and without the outset");
}
