use std::cell::Cell;

use hobel::{Cx, El, Key, TouchPhase, col, el, test::TestApp};

use crate::{Button, Kit, root};

use super::{
    AnnotationEvent::*, AnnotationOverlay, AnnotationState, AnnotationStatus::*, FrameTransform, HitTarget, HitTester,
    MarkState, MarkTool,
};

const GEN: u64 = 12;
const DIGEST: u64 = 81;
const OWNER: u64 = 8;

fn source() -> FrameTransform {
    FrameTransform::new([0.0; 2], [0.0, 0.0, 100.0, 100.0], 1.0, [0.0; 2], 1.0).unwrap()
}

fn editing() -> AnnotationState {
    let mut state = AnnotationState::default();
    state.begin_freeze(5);
    assert!(state.commit_frozen_frame(GEN, DIGEST));
    state
}

fn no_hit(_: u64, _: [f32; 2]) -> Option<HitTarget> {
    None
}

fn stroke(state: &mut AnnotationState, tool: MarkTool, from: [f32; 2], to: [f32; 2], hit: &dyn HitTester) {
    state.set_tool(tool);
    assert_eq!(state.step(PointerDown { pointer_id: OWNER, at: from }, GEN, source(), hit), Updated);
    assert_eq!(state.step(PointerUp { pointer_id: OWNER, at: to }, GEN, source(), hit), Updated);
}

#[test]
fn transform_inverts_letterbox_offset_zoom_pan_and_dpi() {
    let transform = FrameTransform::new([20.0, 40.0], [40.0, 30.0, 200.0, 100.0], 1.5, [10.0, -5.0], 2.0).unwrap();
    assert_eq!(transform.display_rect(), [20.0, 40.0, 300.0, 150.0]);
    assert_eq!(transform.normalize([190.0, 230.0]), Some([0.25, 0.5]));
    assert_eq!(transform.normalize([40.0, 80.0]), Some([0.0, 0.0]));
    assert_eq!(transform.normalize([640.0, 380.0]), Some([1.0, 1.0]));
    assert_eq!(transform.normalize([39.99, 80.0]), None);
    assert_eq!(transform.normalize_clipped([-60.0, 500.0]), Some([0.0, 1.0]));
    assert_eq!(transform.normalize_clipped([f32::NAN, 100.0]), None);
}

#[test]
fn only_the_owned_pointer_can_add_end_or_cancel_a_stroke() {
    let mut state = editing();
    state.set_tool(MarkTool::Freehand);
    let start = [25.0, 25.0];
    assert_eq!(state.step(PointerDown { pointer_id: OWNER, at: start }, GEN, source(), &no_hit), Updated);
    let secondary = 11;
    for event in [
        PointerDown { pointer_id: secondary, at: [75.0; 2] },
        PointerMove { pointer_id: secondary, at: [60.0; 2] },
        PointerUp { pointer_id: secondary, at: [30.0; 2] },
        PointerCancel { pointer_id: secondary },
    ] {
        assert_eq!(state.step(event, GEN, source(), &no_hit), Ignored);
    }
    assert!(state.marks().is_empty());
    state.step(PointerMove { pointer_id: OWNER, at: [40.0, -30.0] }, GEN, source(), &no_hit);
    state.step(PointerUp { pointer_id: OWNER, at: [200.0, 40.0] }, GEN, source(), &no_hit);
    assert_eq!(state.marks()[0].points(), &[[0.25, 0.25], [0.4, 0.0], [1.0, 0.4]]);
    assert!(matches!(state.phase(), MarkState::Editing { frame_gen: GEN, hit_map_digest: DIGEST }));
}

#[test]
fn escape_and_cancel_discard_only_the_unfinished_stroke() {
    let mut state = editing();
    stroke(&mut state, MarkTool::Pin, [20.0; 2], [20.0; 2], &no_hit);
    let id = state.marks()[0].id();
    state.set_tool(MarkTool::Arrow);
    for event in [Escape, PointerCancel { pointer_id: OWNER }] {
        state.step(PointerDown { pointer_id: OWNER, at: [50.0; 2] }, GEN, source(), &no_hit);
        state.step(PointerMove { pointer_id: OWNER, at: [75.0; 2] }, GEN, source(), &no_hit);
        assert_eq!(state.step(event, GEN, source(), &no_hit), Updated);
        assert!(matches!(state.phase(), MarkState::Editing { .. }));
        assert_eq!(state.marks().len(), 1);
        assert_eq!(state.marks()[0].id(), id);
    }
}

#[test]
fn outside_starts_and_degenerate_shapes_never_hit_test() {
    let mut state = editing();
    let hits = Cell::new(0);
    let test = |_, _| {
        hits.set(hits.get() + 1);
        None
    };
    assert_eq!(state.step(PointerDown { pointer_id: OWNER, at: [-0.01, 30.0] }, GEN, source(), &test), Ignored);
    for tool in [MarkTool::Circle, MarkTool::Box] {
        stroke(&mut state, tool, [50.0, 40.0], [50.0, 60.0], &test);
    }
    stroke(&mut state, MarkTool::Arrow, [50.0; 2], [50.001; 2], &test);
    assert!(state.marks().is_empty());
    assert_eq!(hits.get(), 0);
}

#[test]
fn semantic_anchors_and_ink_bounds_match_the_drawn_marks() {
    let mut state = editing();
    let last = Cell::new(None);
    let hit = |generation, at| {
        last.set(Some((generation, at)));
        Some(HitTarget { id: "target".into() })
    };
    for (tool, end, anchor) in [
        (MarkTool::Pin, [25.0; 2], [0.25; 2]),
        (MarkTool::Arrow, [75.0, 25.0], [0.75, 0.25]),
        (MarkTool::Box, [75.0; 2], [0.5; 2]),
        (MarkTool::Circle, [75.0; 2], [0.5; 2]),
        (MarkTool::Freehand, [75.0; 2], [0.25; 2]),
    ] {
        stroke(&mut state, tool, [25.0; 2], end, &hit);
        let mark = state.marks().last().unwrap();
        assert_eq!(last.get(), Some((GEN, anchor)));
        assert_eq!(mark.anchor(), anchor);
        assert_eq!(mark.target().unwrap().id, "target");
    }
    let pin = state.marks()[0].bounds();
    assert!((pin.w - 0.036).abs() < 1e-6);
    let arrow = state.marks()[1].bounds();
    assert!((arrow.h - 0.0445).abs() < 1e-6, "includes both arrow wings: {arrow:?}");
    let bounds = state.marks()[2].bounds();
    assert!((bounds.x - 0.247).abs() < 1e-6 && (bounds.w - 0.506).abs() < 1e-6);
    stroke(&mut state, MarkTool::Pin, [0.0; 2], [0.0; 2], &hit);
    assert_eq!(state.marks().last().unwrap().bounds().x, 0.0);
}

#[test]
fn structural_undo_and_redo_restore_badge_order_and_notes() {
    let mut state = editing();
    stroke(&mut state, MarkTool::Pin, [20.0; 2], [20.0; 2], &no_hit);
    stroke(&mut state, MarkTool::Pin, [60.0; 2], [60.0; 2], &no_hit);
    let id = state.marks()[0].id();
    state.mark_note_mut(id).unwrap().replace_text("first note");
    assert!(state.delete_mark(id));
    assert_ne!(state.marks()[0].id(), id);
    assert!(state.undo());
    assert_eq!(state.marks()[0].id(), id);
    assert_eq!(state.marks()[0].note().text, "first note");
    assert!(state.redo());
    assert!(state.clear_marks());
    assert!(state.marks().is_empty());
    assert!(state.undo());
    assert_eq!(state.marks().len(), 1);
    stroke(&mut state, MarkTool::Pin, [80.0; 2], [80.0; 2], &no_hit);
    assert!(!state.redo(), "new edits discard the abandoned redo branch");
}

#[test]
fn stale_generation_rejects_pointer_input_and_submit_until_recapture() {
    let mut state = editing();
    stroke(&mut state, MarkTool::Pin, [20.0; 2], [20.0; 2], &no_hit);
    assert_eq!(state.step(Submit, GEN, source(), &no_hit), ReadyToSubmit);
    state.step(PointerDown { pointer_id: OWNER, at: [40.0; 2] }, GEN, source(), &no_hit);
    assert_eq!(
        state.step(PointerUp { pointer_id: OWNER, at: [75.0; 2] }, GEN + 1, source(), &no_hit),
        RecaptureRequired
    );
    assert_eq!(state.step(Submit, GEN + 1, source(), &no_hit), RecaptureRequired);
    assert_eq!(state.marks().len(), 1);
    state.begin_freeze(13);
    state.begin_freeze(14);
    assert!(!state.commit_requested_frame(13, GEN + 1, DIGEST));
    assert!(state.commit_requested_frame(14, GEN + 1, DIGEST));
    assert!(state.marks().is_empty());
    assert!(!state.can_undo());
}

struct App {
    annotation: AnnotationState,
    background: bool,
    status: Option<super::AnnotationStatus>,
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    let mut layers = Vec::new();
    let transform = FrameTransform::new([0.0; 2], [28.0, 90.0, 280.0, 240.0], 1.0, [0.0; 2], 2.0).unwrap();
    AnnotationOverlay::new("annotate", |s: &mut App| &mut s.annotation, |_| GEN, no_hit)
        .on_status(|s, status, _| s.status = Some(status))
        .build(s, &s.annotation, Some((transform, el().fill(k.c.bg_deep))), &k, &mut layers);
    root(
        col().child(Button::new("Background").on_press(|s: &mut App| s.background = true).build(&k).key("background")),
        layers,
    )
}

#[test]
fn mounted_overlay_blocks_the_background_and_keeps_the_primary_touch_and_note() {
    let mut state = editing();
    state.set_tool(MarkTool::Freehand);
    let mut app =
        TestApp::new((650.0, 430.0), App { annotation: state, background: false, status: None }, view).touch(true);
    app.tap_point(8.0, 15.0);
    assert!(!app.state().background);
    for (id, phase, x, y, time) in [
        (1, TouchPhase::Started, 97.0, 150.0, 0.01),
        (2, TouchPhase::Started, 145.0, 180.0, 0.02),
        (2, TouchPhase::Moved, 222.0, 215.0, 0.03),
        (2, TouchPhase::Ended, 222.0, 215.0, 0.04),
        (1, TouchPhase::Moved, 156.0, 212.0, 0.05),
        (1, TouchPhase::Ended, 171.0, 224.0, 0.06),
    ] {
        app.runtime_mut().touch(id, phase, x, y, time);
        app.tick();
    }
    assert_eq!(app.state().annotation.marks().len(), 1);
    assert_eq!(app.state().annotation.marks()[0].points().len(), 3);
    app.runtime_mut().pointer_down(220.0, 250.0);
    app.runtime_mut().pointer_move(260.0, 280.0);
    app.tick();
    assert!(matches!(app.state().annotation.phase(), MarkState::Drawing { .. }));
    app.press_key(Key::Escape);
    assert!(matches!(app.state().annotation.phase(), MarkState::Editing { .. }));
    assert_eq!(app.state().annotation.marks().len(), 1);
    app.tap_key("annotate-mark-1");
    app.type_text("First note");
    assert_eq!(app.state().annotation.marks()[0].note().text, "First note");
    app.tap_key("annotate-submit");
    assert_eq!(app.state().status, Some(ReadyToSubmit));
}
