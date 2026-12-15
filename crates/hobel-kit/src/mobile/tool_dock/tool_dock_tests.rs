use hobel::{
    Cx, El, Key, Mods, TouchPhase,
    accesskit::{Action, ActionData},
    col, el,
    test::TestApp,
};

use super::machine::Event;
use super::{
    ToolDock, ToolDockBadge, ToolDockEvent, ToolDockGesture, ToolDockItem, ToolDockPlacement, ToolDockState, move_item,
};
use crate::{Kit, glyphs};

struct Workspace {
    dock: ToolDockState,
    items: Vec<ToolDockItem>,
    selected: String,
    selections: usize,
    sheet_open: bool,
    placement: ToolDockPlacement,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            dock: ToolDockState::default(),
            items: vec![
                ToolDockItem::new("notes", "Notes").icon(&glyphs::COPY),
                ToolDockItem::new("search", "Search").icon(&glyphs::SEARCH).badge(ToolDockBadge::Count(2)),
                ToolDockItem::new("tasks", "Tasks").icon(&glyphs::PLUS).badge(ToolDockBadge::Dot),
            ],
            selected: "notes".into(),
            selections: 0,
            sheet_open: false,
            placement: ToolDockPlacement::Bottom,
        }
    }
}

fn view(s: &Workspace, cx: &mut Cx<Workspace>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    let dock = ToolDock::new(
        "dock",
        "Tools",
        &s.dock,
        &s.items,
        |s: &mut Workspace| &mut s.dock,
        |s, event, _| match event {
            ToolDockEvent::Select(index) => {
                s.selected = s.items[index].id().into();
                s.selections += 1;
            }
            ToolDockEvent::Move { from, to } => assert!(move_item(&mut s.items, from, to)),
        },
    )
    .active(&s.selected)
    .placement(s.placement)
    .tabs_sheet(3, "Open tabs", |s, _| s.sheet_open = true)
    .build(&k, cx);
    let workspace = el().key("workspace").grow(1.0).w_full();
    let frame = col().w_full().h_full();
    match s.placement {
        ToolDockPlacement::Bottom => frame.child(workspace).children(dock),
        ToolDockPlacement::Top => frame.children(dock).child(workspace),
    }
}

fn phone(placement: ToolDockPlacement) -> TestApp<Workspace> {
    let mut app = TestApp::phone(Workspace { placement, ..Workspace::default() }, view);
    app.runtime_mut().poll = Some(|s, now, _| s.dock.poll(now));
    app
}

fn dock() -> TestApp<Workspace> {
    phone(ToolDockPlacement::Bottom)
}

fn order(app: &TestApp<Workspace>) -> Vec<&str> {
    app.state().items.iter().map(ToolDockItem::id).collect()
}

fn center(app: &TestApp<Workspace>, key: &str) -> (f32, f32) {
    let [x, y, w, h] = app.key(key).rect;
    (x + w * 0.5, y + h * 0.5)
}

fn touch(app: &mut TestApp<Workspace>, phase: TouchPhase, (x, y): (f32, f32)) {
    app.runtime_mut().touch(47, phase, x, y, 0.0);
    app.tick();
}

fn held(app: &mut TestApp<Workspace>) -> ((f32, f32), (f32, f32)) {
    let start = center(app, "dock-tool-notes");
    let end = center(app, "dock-tool-tasks");
    touch(app, TouchPhase::Started, start);
    assert!(matches!(app.state().dock.gesture(), ToolDockGesture::Pressing { .. }));
    app.advance(0.30);
    assert!(matches!(app.state().dock.gesture(), ToolDockGesture::Pressing { .. }));
    app.advance(0.06);
    assert!(matches!(app.state().dock.gesture(), ToolDockGesture::Dragging { source_index: 0, target_index: 0, .. }));
    (start, end)
}

fn assert_idle(app: &mut TestApp<Workspace>) {
    app.settle();
    assert_eq!(app.state().dock.gesture(), ToolDockGesture::Idle);
    assert_eq!(app.runtime().wake_deadline(), None);
    assert!(!app.tick(), "a settled dock does not request another frame");
}

#[test]
fn quick_tap_selects_once_and_a_long_hold_commits_only_on_release() {
    let mut app = dock();
    assert_idle(&mut app);
    app.tap_key("dock-tool-search");
    assert_eq!(app.state().selected, "search");
    assert_eq!(app.state().selections, 1);
    let (_, (end_x, end_y)) = held(&mut app);
    // A second finger over another tool must not replace the held capture.
    app.runtime_mut().touch(48, TouchPhase::Started, end_x, end_y, 0.0);
    app.runtime_mut().touch(48, TouchPhase::Ended, end_x, end_y, 0.0);
    app.tick();
    touch(&mut app, TouchPhase::Moved, (end_x + 3.0, end_y));
    assert!(app.find_key("dock-insertion").is_some());
    assert!(matches!(app.state().dock.gesture(), ToolDockGesture::Dragging { target_index: 2, .. }));
    assert_eq!(order(&app), ["notes", "search", "tasks"]);
    touch(&mut app, TouchPhase::Ended, (end_x + 3.0, end_y));
    assert_eq!(order(&app), ["search", "tasks", "notes"]);
    assert_eq!(app.state().selections, 1);
    assert_idle(&mut app);
}

#[test]
fn pre_hold_slop_cancels_even_if_the_finger_returns_to_its_start() {
    let mut app = dock();
    let (x, y) = center(&app, "dock-tool-search");
    touch(&mut app, TouchPhase::Started, (x, y));
    touch(&mut app, TouchPhase::Moved, (x + 10.0, y));
    assert_eq!(app.state().dock.gesture(), ToolDockGesture::Idle);
    touch(&mut app, TouchPhase::Moved, (x, y));
    app.advance(0.40);
    touch(&mut app, TouchPhase::Ended, (x, y));
    assert_eq!(app.state().selections, 0);
    assert_eq!(order(&app), ["notes", "search", "tasks"]);
    assert_idle(&mut app);
}

#[test]
fn touch_cancel_and_escape_remove_the_preview_without_selecting_or_reordering() {
    for escape in [false, true] {
        let mut app = dock();
        let (_, (x, y)) = held(&mut app);
        touch(&mut app, TouchPhase::Moved, (x + 3.0, y));
        assert!(app.find_key("dock-insertion").is_some());
        if escape {
            app.press_back();
            touch(&mut app, TouchPhase::Ended, (x, y));
        } else {
            touch(&mut app, TouchPhase::Cancelled, (x, y));
        }
        assert!(app.find_key("dock-insertion").is_none());
        assert_eq!(app.state().selections, 0);
        assert_eq!(order(&app), ["notes", "search", "tasks"]);
        assert_idle(&mut app);
    }
}

#[test]
fn fixed_height_and_touch_targets_respect_safe_area_and_hide_for_the_keyboard() {
    for (placement, height) in [(ToolDockPlacement::Bottom, 90.0), (ToolDockPlacement::Top, 56.0)] {
        let mut app = phone(placement);
        assert_eq!(app.key("dock").rect[3], height);
        for key in ["dock-tool-notes", "dock-tool-search", "dock-tool-tasks", "dock-tabs"] {
            let [_, _, w, h] = app.key(key).rect;
            assert!(w >= 44.0 && h >= 44.0, "{key} is {w}×{h}");
        }
        app.assert_a11y_guidelines();
        app.tap_key("dock-tabs");
        assert!(app.state().sheet_open);
        app.set_keyboard_inset(280.0);
        assert!(app.find_key("dock").is_none());
        app.set_keyboard_inset(0.0);
        assert_eq!(app.key("dock").rect[3], height);
    }
}

#[test]
fn keyboard_and_accesskit_can_move_a_tool_without_a_pointer() {
    let mut app = dock();
    let key = "dock-tool-search";
    assert!(app.runtime_mut().accessibility_action(key, Action::Focus, None));
    app.tick();
    app.press_key_with_mods(Key::Right, Mods { alt: true, ..Mods::default() });
    assert_eq!(order(&app), ["notes", "tasks", "search"]);
    assert!(app.key(key).focused);
    let tree = app.runtime().accessibility_tree();
    let custom = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some(key))
        .and_then(|(_, node)| node.custom_actions().iter().find(|a| a.description == "Move earlier"))
        .expect("screen reader action")
        .id;
    assert!(app.runtime_mut().accessibility_action(key, Action::CustomAction, Some(ActionData::CustomAction(custom))));
    app.tick();
    assert_eq!(order(&app), ["notes", "search", "tasks"]);
    app.press_key(Key::Enter);
    assert_eq!(app.state().selected, "search");
    assert_eq!(app.state().selections, 1);
    assert_idle(&mut app);
}

#[test]
fn a_stale_hold_wakeup_cannot_lift_a_new_capture() {
    let mut state = ToolDockState::default();
    state.step(Event::PointerDown { index: 0, origin_x: 0.0, now_sec: 0.0 });
    let ToolDockGesture::Pressing { attempt, pointer_id, .. } = state.gesture() else { panic!("first press") };
    state.step(Event::PointerCancel(pointer_id));
    state.step(Event::PointerDown { index: 1, origin_x: 0.0, now_sec: 0.1 });
    state.step(Event::PollClock { now_sec: 0.6, attempt });
    assert!(matches!(state.gesture(), ToolDockGesture::Pressing { index: 1, .. }));
    assert!(state.poll(0.6));
    assert!(matches!(state.gesture(), ToolDockGesture::Dragging { source_index: 1, .. }));
}
