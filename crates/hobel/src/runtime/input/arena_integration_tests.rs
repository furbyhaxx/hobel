use super::{Axis, RecognizerKind};
use crate::runtime::input::touch::TouchPhase;
use crate::runtime::Runtime;
use crate::{col, el, row, text, Cx, Drag, El, Env, Phase, ScrollSpec, TextStyle};

#[derive(Default)]
struct State {
    presses: usize,
    doubles: usize,
    holds: usize,
    drags: Vec<(Phase, bool)>,
    magnifies: usize,
    show: bool,
}

fn node(rt: &Runtime<State>, key: &str) -> crate::NodeId {
    rt.tree
        .nodes
        .iter()
        .find(|n| n.key.as_deref() == Some(key))
        .unwrap()
        .id
}

#[test]
fn carousel_and_vertical_list_choose_the_moving_axis() {
    fn view(_: &State, _: &mut Cx<State>) -> El {
        col()
            .key("list")
            .size(200.0, 200.0)
            .scroll(ScrollSpec::default())
            .child(
                row()
                    .key("carousel")
                    .size(200.0, 80.0)
                    .scroll_x()
                    .children((0..10).map(|i| {
                        el().key(format!("card{i}"))
                            .size(80.0, 80.0)
                            .on_press(|s: &mut State| s.presses += 1)
                    })),
            )
            .child(el().size(200.0, 600.0))
    }
    let mut rt = Runtime::new(State::default(), view, (200.0, 200.0), Env::default());
    rt.frame(0.0);
    let carousel = node(&rt, "carousel");
    let list = node(&rt, "list");
    rt.touch(1, TouchPhase::Started, 150.0, 40.0, 0.0);
    rt.touch(1, TouchPhase::Moved, 80.0, 42.0, 0.02);
    assert_eq!(
        rt.pointer.arena.winner(1),
        Some((RecognizerKind::Scroll(Axis::Horizontal), carousel))
    );
    rt.touch(1, TouchPhase::Ended, 80.0, 42.0, 0.04);
    rt.frame(0.0);
    assert!(rt.scroll.scrolls[&carousel].x.offset > 50.0);
    assert_eq!(rt.scroll.scrolls[&list].offset, 0.0);
    rt.touch(2, TouchPhase::Started, 150.0, 50.0, 1.0);
    rt.touch(2, TouchPhase::Moved, 148.0, 5.0, 1.02);
    assert_eq!(
        rt.pointer.arena.winner(2),
        Some((RecognizerKind::Scroll(Axis::Vertical), list))
    );
    rt.touch(2, TouchPhase::Ended, 148.0, 5.0, 1.04);
    rt.frame(0.0);
    assert!(rt.scroll.scrolls[&list].offset > 30.0);
    assert_eq!(rt.state.presses, 0);
}

#[test]
fn active_text_selection_does_not_claim_the_pager() {
    use crate::runtime::selection::touch_ui::Handle;
    fn view(_: &State, _: &mut Cx<State>) -> El {
        row()
            .key("pager")
            .size(200.0, 80.0)
            .on_drag(|s: &mut State, d: &mut Drag, _| s.drags.push((d.phase, d.cancelled())))
            .claims_drag_axis(true)
            .child(
                text("selectable words here")
                    .key("copy")
                    .font(TextStyle::new(14.0, 400.0))
                    .size(200.0, 80.0)
                    .selectable(true),
            )
    }
    let mut rt = Runtime::new(State::default(), view, (200.0, 80.0), Env::new(true, 1.0));
    rt.core_mut().host.text_menus = true;
    rt.frame(0.0);
    let r = rt.presented("copy").unwrap().0;
    let (x, y) = (r[0] + 10.0, r[1] + r[3] * 0.5);
    rt.touch(1, TouchPhase::Started, x, y, 0.0);
    rt.frame(0.6);
    rt.touch(1, TouchPhase::Ended, x, y, 0.6);
    rt.frame(0.0);
    assert!(rt.core_mut().take_text_menu().is_some());
    rt.resolve_popup(None).unwrap();
    let snap = rt.core().touch_selection_snapshot().unwrap();
    assert!(rt
        .core_mut()
        .touch_handle_grab(Handle::End, snap.end.unwrap().x, y));
    rt.touch(2, TouchPhase::Started, x, y, 1.0);
    rt.touch(2, TouchPhase::Moved, x + 50.0, y, 1.02);
    assert_eq!(
        rt.pointer.arena.winner(2).map(|winner| winner.0),
        Some(RecognizerKind::TextSelect)
    );
    rt.touch(2, TouchPhase::Ended, x + 50.0, y, 1.04);
    rt.core_mut().touch_handle_release();
    rt.frame(0.0);
    assert!(rt.state.drags.is_empty());
}

#[test]
fn tap_double_tap_and_hold_do_not_fire_the_hold_during_taps() {
    fn view(_: &State, _: &mut Cx<State>) -> El {
        el().key("button")
            .size(200.0, 100.0)
            .on_press(|s: &mut State| s.presses += 1)
            .on_double_press(|s: &mut State| s.doubles += 1)
            .on_secondary_press(|s: &mut State, _, _| s.holds += 1)
    }
    let mut rt = Runtime::new(State::default(), view, (200.0, 100.0), Env::default());
    rt.frame.set_test_clock(crate::ManualClock::new(60.0));
    rt.frame.enable_trace_channels(true);
    rt.frame(0.0);
    for id in [1, 2] {
        rt.touch(id, TouchPhase::Started, 50.0, 50.0, 0.0);
        rt.touch(id, TouchPhase::Ended, 50.0, 50.0, 0.01);
        rt.frame(0.0);
    }
    assert_eq!(
        (rt.state.presses, rt.state.doubles, rt.state.holds),
        (2, 1, 0)
    );
    rt.frame.test_clock_mut().unwrap().seek(2.0);
    rt.touch(3, TouchPhase::Started, 50.0, 50.0, 2.0);
    rt.frame.test_clock_mut().unwrap().seek(2.6);
    rt.frame(0.0);
    assert_eq!(
        rt.pointer.arena.winner(3).map(|winner| winner.0),
        Some(RecognizerKind::LongPress)
    );
    rt.touch(3, TouchPhase::Ended, 50.0, 50.0, 2.6);
    rt.frame(0.0);
    assert_eq!(
        (rt.state.presses, rt.state.doubles, rt.state.holds),
        (2, 1, 1)
    );
    assert!(rt
        .events
        .iter()
        .any(|event| event.contains("recognizer=LongPress") && event.contains("reason=Accepted")));
    assert!(rt
        .events
        .iter()
        .any(|event| event.contains("recognizer=LongPress")
            && event.contains("reason=TimerReleased")));
}

#[test]
fn pinch_preempts_a_winning_single_finger_drag() {
    fn view(_: &State, _: &mut Cx<State>) -> El {
        el().key("chart")
            .size(200.0, 200.0)
            .on_drag(|s: &mut State, d: &mut Drag, _| s.drags.push((d.phase, d.cancelled())))
            .touch_drag_axis(true)
            .on_magnify(|s: &mut State, _, _| {
                s.magnifies += 1;
                true
            })
    }
    let mut rt = Runtime::new(State::default(), view, (200.0, 200.0), Env::default());
    rt.frame(0.0);
    rt.touch(1, TouchPhase::Started, 50.0, 70.0, 0.0);
    rt.touch(1, TouchPhase::Moved, 75.0, 70.0, 0.01);
    assert_eq!(
        rt.pointer.arena.winner(1).map(|winner| winner.0),
        Some(RecognizerKind::Drag(Axis::Horizontal))
    );
    rt.touch(2, TouchPhase::Started, 120.0, 70.0, 0.02);
    assert_eq!(
        rt.pointer.arena.winner(1).map(|winner| winner.0),
        Some(RecognizerKind::PinchRotate)
    );
    rt.touch(2, TouchPhase::Moved, 155.0, 70.0, 0.03);
    rt.touch(2, TouchPhase::Ended, 155.0, 70.0, 0.04);
    rt.touch(1, TouchPhase::Ended, 75.0, 70.0, 0.05);
    rt.frame(0.0);
    assert!(rt.state.drags.contains(&(Phase::Up, true)));
    assert!(rt.state.magnifies > 0);
}

#[test]
fn immediate_touch_drag_accepts_only_after_slop() {
    fn view(_: &State, _: &mut Cx<State>) -> El {
        el().key("drag")
            .size(100.0, 100.0)
            .on_drag(|s: &mut State, d: &mut Drag, _| s.drags.push((d.phase, d.cancelled())))
            .touch_drags_at_once()
    }
    let mut rt = Runtime::new(State::default(), view, (100.0, 100.0), Env::default());
    rt.frame(0.0);
    rt.touch(1, TouchPhase::Started, 20.0, 20.0, 0.0);
    rt.touch(1, TouchPhase::Moved, 21.0, 20.0, 0.01);
    assert_eq!(rt.pointer.arena.winner(1), None);
    rt.touch(1, TouchPhase::Moved, 35.0, 20.0, 0.02);
    assert_eq!(
        rt.pointer.arena.winner(1).map(|winner| winner.0),
        Some(RecognizerKind::Drag(Axis::Horizontal))
    );
    rt.touch(1, TouchPhase::Ended, 35.0, 20.0, 0.03);
    rt.frame(0.0);
    assert!(rt.state.drags.contains(&(Phase::Up, false)));
}

#[test]
fn unmount_cancels_pending_and_winning_nodes() {
    fn view(s: &State, _: &mut Cx<State>) -> El {
        col().size(200.0, 100.0).children(s.show.then(|| {
            el().key("item")
                .size(200.0, 100.0)
                .on_press(|s: &mut State| s.presses += 1)
                .on_drag(|s: &mut State, d: &mut Drag, _| s.drags.push((d.phase, d.cancelled())))
                .touch_drag_axis(true)
        }))
    }
    let mut rt = Runtime::new(
        State {
            show: true,
            ..State::default()
        },
        view,
        (200.0, 100.0),
        Env::default(),
    );
    rt.frame(0.0);
    rt.touch(1, TouchPhase::Started, 50.0, 50.0, 0.0);
    rt.update(|s, _| s.show = false);
    rt.frame(0.0);
    rt.touch(1, TouchPhase::Ended, 50.0, 50.0, 0.1);
    rt.frame(0.0);
    assert_eq!(rt.state.presses, 0);
    rt.update(|s, _| s.show = true);
    rt.frame(0.0);
    rt.state.drags.clear();
    rt.touch(2, TouchPhase::Started, 50.0, 50.0, 1.0);
    rt.touch(2, TouchPhase::Moved, 90.0, 50.0, 1.02);
    assert_eq!(
        rt.pointer.arena.winner(2).map(|winner| winner.0),
        Some(RecognizerKind::Drag(Axis::Horizontal))
    );
    rt.update(|s, _| s.show = false);
    rt.frame(0.0);
    rt.touch(2, TouchPhase::Ended, 90.0, 50.0, 1.04);
    rt.frame(0.0);
    assert!(rt.state.drags.contains(&(Phase::Up, true)));
    assert_eq!(rt.state.presses, 0);
}

#[test]
fn keyed_pressed_node_follows_an_unkeyed_ancestor_shift() {
    fn view(s: &State, _: &mut Cx<State>) -> El {
        col()
            .size(200.0, 100.0)
            .children(s.show.then(|| el().absolute(150.0, 80.0).size(1.0, 1.0)))
            .child(
                col().absolute(0.0, 0.0).size(100.0, 50.0).child(
                    el().key("button")
                        .size(100.0, 50.0)
                        .on_press(|s: &mut State| s.presses += 1),
                ),
            )
    }
    let mut rt = Runtime::new(State::default(), view, (200.0, 100.0), Env::default());
    rt.frame(0.0);
    rt.touch(1, TouchPhase::Started, 30.0, 25.0, 0.0);
    let old_path = rt.pointer.press.path().unwrap().to_owned();
    rt.update(|state, _| state.show = true);
    rt.frame(0.0);
    assert_ne!(rt.pointer.press.path(), Some(old_path.as_str()));
    rt.touch(1, TouchPhase::Ended, 30.0, 25.0, 0.1);
    rt.frame(0.0);
    assert_eq!(rt.state.presses, 1);
}

#[test]
fn pen_release_only_motion_marks_immediate_drag_as_moved() {
    fn immediate(_: &State, _: &mut Cx<State>) -> El {
        el().size(100.0, 100.0)
            .on_press(|s: &mut State| s.presses += 1)
            .on_drag(|s: &mut State, d: &mut Drag, _| s.drags.push((d.phase, d.cancelled())))
            .touch_drags_at_once()
    }
    let mut rt = Runtime::new(State::default(), immediate, (100.0, 100.0), Env::default());
    rt.frame(0.0);
    {
        let (core, mut app) = rt.split_mut();
        core.touch_with_pointer(
            &mut app,
            3,
            TouchPhase::Started,
            20.0,
            20.0,
            0.0,
            crate::runtime::PrimaryPointer::Hover,
            true,
        );
        core.touch_with_pointer(
            &mut app,
            3,
            TouchPhase::Ended,
            25.0,
            20.0,
            0.01,
            crate::runtime::PrimaryPointer::Hover,
            true,
        );
    }
    rt.frame(0.0);
    assert_eq!(rt.state.presses, 0);
    assert!(rt.state.drags.contains(&(Phase::Up, false)));
}

#[test]
fn mouse_ancestor_claim_resolves_in_its_own_arena() {
    fn view(_: &State, _: &mut Cx<State>) -> El {
        row()
            .key("pager")
            .size(200.0, 100.0)
            .on_drag(|s: &mut State, d: &mut Drag, _| s.drags.push((d.phase, d.cancelled())))
            .claims_drag_axis(true)
            .child(
                el().key("button")
                    .size(200.0, 100.0)
                    .on_press(|s: &mut State| s.presses += 1),
            )
    }
    let mut rt = Runtime::new(State::default(), view, (200.0, 100.0), Env::default());
    rt.frame.enable_trace_channels(true);
    rt.frame(0.0);
    let pager = node(&rt, "pager");
    rt.pointer_move(40.0, 50.0);
    rt.pointer_down(40.0, 50.0);
    rt.pointer_move(80.0, 50.0);
    assert_eq!(
        rt.pointer.arena.mouse_winner(),
        Some((RecognizerKind::Drag(Axis::Horizontal), pager))
    );
    rt.pointer_up(80.0, 50.0);
    rt.frame(0.0);
    assert_eq!(rt.state.presses, 0);
    assert!(rt.state.drags.contains(&(Phase::Up, false)));
    assert!(rt
        .events
        .iter()
        .any(|event| event.contains("source=mouse") && event.contains("reason=Accepted")));
}

#[test]
fn mouse_cross_axis_yield_keeps_a_short_click() {
    fn view(_: &State, _: &mut Cx<State>) -> El {
        row()
            .size(100.0, 100.0)
            .on_drag(|_: &mut State, _: &mut Drag, _| {})
            .claims_drag_axis(true)
            .drag_threshold(1.0)
            .child(
                el().size(100.0, 100.0)
                    .on_press(|s: &mut State| s.presses += 1),
            )
    }
    let mut rt = Runtime::new(State::default(), view, (100.0, 100.0), Env::default());
    rt.frame(0.0);
    rt.pointer_move(30.0, 30.0);
    rt.pointer_down(30.0, 30.0);
    rt.pointer_move(30.0, 32.0);
    rt.pointer_up(30.0, 32.0);
    rt.frame(0.0);
    assert_eq!(rt.state.presses, 1);
}

#[test]
fn android_stylus_and_eraser_use_pen_slop_and_keep_each_sample() {
    use crate::platform::android::touch::sample;
    use crate::{TouchSample, TouchTool};

    #[derive(Default)]
    struct Ink {
        press: Option<TouchSample>,
        stroke: Vec<(Phase, Option<TouchSample>)>,
    }
    fn view(_: &Ink, _: &mut Cx<Ink>) -> El {
        el().size(100.0, 100.0)
            .on_any_press(|s: &mut Ink, _, p, _| s.press = p.touch)
            .on_drag(|s: &mut Ink, d, _| s.stroke.push((d.phase, d.touch)))
    }
    for (raw, tool, pen) in [(1, TouchTool::Finger, false), (2, TouchTool::Stylus, true), (4, TouchTool::Eraser, true)] {
        let mut rt = Runtime::new(Ink::default(), view, (100.0, 100.0), Env::default());
        rt.frame(0.0);
        let down = sample(raw, 0.25, 0.1, -0.7);
        let moved = sample(raw, 1.2, 0.4, 0.5);
        let up = sample(raw, 0.0, 0.2, 0.6);
        assert_eq!(down.tool, tool);
        {
            let (core, mut app) = rt.split_mut();
            core.touch_sample(&mut app, 1, TouchPhase::Started, (20.0, 20.0), 0.0, Some(down));
            core.touch_sample(&mut app, 1, TouchPhase::Moved, (25.0, 20.0), 0.01, Some(moved));
        }
        assert_eq!(rt.pointer.arena.winner(1).map(|winner| winner.0), pen.then_some(RecognizerKind::Drag(Axis::Horizontal)));
        rt.frame(0.0);
        assert_eq!(rt.state.press, Some(down));
        if pen {
            assert_eq!(rt.state.stroke, [(Phase::Down, Some(down)), (Phase::Move, Some(moved))]);
        } else {
            assert_eq!(rt.state.stroke, [(Phase::Down, Some(down))]);
            let (core, mut app) = rt.split_mut();
            core.touch_sample(&mut app, 1, TouchPhase::Moved, (30.0, 20.0), 0.015, Some(moved));
            rt.frame(0.0);
            assert_eq!(rt.state.stroke, [(Phase::Down, Some(down)), (Phase::Move, Some(moved))]);
        }
        let (core, mut app) = rt.split_mut();
        core.touch_sample(&mut app, 1, TouchPhase::Ended, (25.0, 20.0), 0.02, Some(up));
        rt.frame(0.0);
        assert_eq!(rt.state.stroke.last(), Some(&(Phase::Up, Some(up))));
    }
}

#[test]
fn host_touch_slop_is_fixed_at_down_and_refreshes_on_pointer_reuse() {
    fn view(_: &State, _: &mut Cx<State>) -> El {
        el().size(100.0, 100.0)
            .on_drag(|s: &mut State, d: &mut Drag, _| s.drags.push((d.phase, d.cancelled())))
    }
    let mut rt = Runtime::new(State::default(), view, (100.0, 100.0), Env::default());
    rt.frame(0.0);
    rt.core_mut().set_touch_settings(Some(12.0), None);
    rt.touch(1, TouchPhase::Started, 20.0, 20.0, 0.0);
    rt.core_mut().set_touch_settings(Some(5.0), None);
    rt.touch(1, TouchPhase::Moved, 31.5, 20.0, 0.01);
    assert_eq!(rt.pointer.arena.winner(1), None);
    rt.touch(1, TouchPhase::Moved, 32.0, 20.0, 0.02);
    assert_eq!(rt.pointer.arena.winner(1), None);
    rt.touch(1, TouchPhase::Moved, 32.5, 20.0, 0.03);
    let drag = Some(RecognizerKind::Drag(Axis::Horizontal));
    assert_eq!(rt.pointer.arena.winner(1).map(|winner| winner.0), drag);
    rt.touch(1, TouchPhase::Cancelled, 32.5, 20.0, 0.04);
    assert_eq!(rt.pointer.arena.winner(1), None);
    rt.touch(1, TouchPhase::Started, 20.0, 20.0, 1.0);
    rt.touch(1, TouchPhase::Moved, 25.5, 20.0, 1.01);
    assert_eq!(rt.pointer.arena.winner(1).map(|winner| winner.0), drag);
    rt.touch(1, TouchPhase::Ended, 25.5, 20.0, 1.02);

    rt.core_mut().set_touch_settings(Some(f32::NAN), None);
    rt.touch(1, TouchPhase::Started, 20.0, 20.0, 2.0);
    rt.touch(1, TouchPhase::Moved, 28.0, 20.0, 2.01);
    assert_eq!(rt.pointer.arena.winner(1), None);
    rt.touch(1, TouchPhase::Moved, 28.5, 20.0, 2.02);
    assert_eq!(rt.pointer.arena.winner(1).map(|winner| winner.0), drag);
    rt.touch(1, TouchPhase::Ended, 28.5, 20.0, 2.03);
}

#[test]
fn identified_pen_uses_its_own_slop_without_changing_touch() {
    fn view(_: &State, _: &mut Cx<State>) -> El {
        el().size(100.0, 100.0)
            .on_drag(|s: &mut State, d: &mut Drag, _| s.drags.push((d.phase, d.cancelled())))
    }
    let mut rt = Runtime::new(State::default(), view, (100.0, 100.0), Env::default());
    rt.frame(0.0);
    {
        let (core, mut app) = rt.split_mut();
        core.touch_with_pointer(
            &mut app,
            1,
            TouchPhase::Started,
            20.0,
            20.0,
            0.0,
            crate::runtime::PrimaryPointer::Hover,
            true,
        );
        core.touch_with_pointer(
            &mut app,
            1,
            TouchPhase::Moved,
            25.0,
            20.0,
            0.01,
            crate::runtime::PrimaryPointer::Hover,
            true,
        );
    }
    assert_eq!(
        rt.pointer.arena.winner(1).map(|winner| winner.0),
        Some(RecognizerKind::Drag(Axis::Horizontal))
    );
    rt.touch(1, TouchPhase::Ended, 25.0, 20.0, 0.02);
    rt.touch(2, TouchPhase::Started, 20.0, 20.0, 1.0);
    rt.touch(2, TouchPhase::Moved, 25.0, 20.0, 1.01);
    assert_eq!(rt.pointer.arena.winner(2), None);
    rt.touch(2, TouchPhase::Ended, 25.0, 20.0, 1.02);
}

#[test]
fn release_only_motion_past_contact_slop_cancels_the_pending_press() {
    fn view(_: &State, _: &mut Cx<State>) -> El {
        el().size(100.0, 100.0)
            .on_press(|s: &mut State| s.presses += 1)
    }
    let mut rt = Runtime::new(State::default(), view, (100.0, 100.0), Env::default());
    rt.frame(0.0);
    {
        let (core, mut app) = rt.split_mut();
        core.touch_with_pointer(
            &mut app,
            1,
            TouchPhase::Started,
            20.0,
            20.0,
            0.0,
            crate::runtime::PrimaryPointer::Hover,
            true,
        );
        core.touch_with_pointer(
            &mut app,
            1,
            TouchPhase::Ended,
            25.0,
            20.0,
            0.01,
            crate::runtime::PrimaryPointer::Hover,
            true,
        );
    }
    rt.touch(2, TouchPhase::Started, 20.0, 20.0, 1.0);
    rt.touch(2, TouchPhase::Ended, 25.0, 20.0, 1.01);
    rt.frame(0.0);
    assert_eq!(rt.state.presses, 1);
}

#[test]
fn touch_gesture_priority_ranks_claimants_only_after_matching_axis_slop() {
    fn view(s: &State, _: &mut Cx<State>) -> El {
        row().key("outer")
            .size(200.0, 120.0)
            .on_drag(|_: &mut State, _: &mut Drag, _| {})
            .claims_drag_axis(true)
            .touch_gesture_priority(if s.show { 2 } else { 1 })
            .child(
                row().key("inner")
                    .size(200.0, 120.0)
                    .on_drag(|_: &mut State, _: &mut Drag, _| {})
                    .claims_drag_axis(true)
                    .touch_gesture_priority(1)
                    .child(el().size(200.0, 120.0).on_press(|s: &mut State| s.presses += 1)),
            )
    }
    for (show, key) in [(false, "inner"), (true, "outer")] {
        let mut rt = Runtime::new(State { show, ..State::default() }, view, (200.0, 120.0), Env::default());
        rt.frame(0.0);
        rt.touch(1, TouchPhase::Started, 20.0, 40.0, 0.0);
        rt.touch(1, TouchPhase::Moved, 28.0, 40.0, 0.01);
        assert_eq!(rt.pointer.arena.winner(1), None);
        rt.touch(1, TouchPhase::Moved, 35.0, 40.0, 0.02);
        assert_eq!(rt.pointer.arena.winner(1), Some((RecognizerKind::Drag(Axis::Horizontal), node(&rt, key))));
        rt.touch(1, TouchPhase::Cancelled, 35.0, 40.0, 0.03);
        rt.frame(0.0);
        assert_eq!(rt.state.presses, 0);
    }
}

#[test]
fn touch_gesture_priority_viewport_cancels_a_direct_drag_once_and_respects_the_axis() {
    fn view(_: &State, _: &mut Cx<State>) -> El {
        col().key("list")
            .size(200.0, 200.0)
            .scroll(ScrollSpec::default())
            .touch_gesture_priority(1)
            .child(
                el().key("handle")
                    .size(200.0, 600.0)
                    .on_press(|s: &mut State| s.presses += 1)
                    .on_drag(|s: &mut State, d: &mut Drag, _| s.drags.push((d.phase, d.cancelled()))),
            )
    }
    let mut rt = Runtime::new(State::default(), view, (200.0, 200.0), Env::default());
    rt.frame(0.0);
    let list = node(&rt, "list");
    rt.touch(1, TouchPhase::Started, 50.0, 100.0, 0.0);
    rt.touch(1, TouchPhase::Moved, 50.0, 70.0, 0.01);
    assert_eq!(rt.pointer.arena.winner(1), Some((RecognizerKind::Scroll(Axis::Vertical), list)));
    rt.touch(1, TouchPhase::Ended, 50.0, 70.0, 0.02);
    rt.frame(0.0);
    assert_eq!(rt.state.drags, [(Phase::Down, false), (Phase::Up, true)]);
    assert_eq!(rt.state.presses, 0);
    assert!(rt.scroll.scrolls[&list].offset > 0.0);

    rt.touch(2, TouchPhase::Started, 50.0, 100.0, 1.0);
    rt.touch(2, TouchPhase::Moved, 90.0, 100.0, 1.01);
    assert_eq!(rt.pointer.arena.winner(2), Some((RecognizerKind::Drag(Axis::Horizontal), node(&rt, "handle"))));
    rt.touch(2, TouchPhase::Ended, 90.0, 100.0, 1.02);
}

#[test]
fn touch_double_tap_interval_leaves_mouse_timing_unchanged() {
    fn view(_: &State, _: &mut Cx<State>) -> El {
        el().size(100.0, 100.0)
            .on_press(|s: &mut State| s.presses += 1)
            .on_double_press(|s: &mut State| s.doubles += 1)
    }
    let mut rt = Runtime::new(State::default(), view, (100.0, 100.0), Env::default());
    rt.frame.set_test_clock(crate::ManualClock::new(60.0));
    rt.frame(0.0);
    rt.core_mut().set_touch_settings(None, Some(0.3));
    for (id, at) in [(1, 0.0), (2, 0.4), (3, 0.6)] {
        rt.frame.test_clock_mut().unwrap().seek(at);
        rt.touch(id, TouchPhase::Started, 30.0, 30.0, at);
        rt.touch(id, TouchPhase::Ended, 30.0, 30.0, at);
        rt.frame(0.0);
        assert_eq!(rt.state.doubles, usize::from(id == 3));
    }
    for at in [2.0, 2.4] {
        rt.frame.test_clock_mut().unwrap().seek(at);
        rt.pointer_move(30.0, 30.0);
        rt.pointer_down(30.0, 30.0);
        rt.pointer_up(30.0, 30.0);
        rt.frame(0.0);
    }
    assert_eq!(rt.state.doubles, 2);
}
