use super::{By, TestApp};
use crate::{col, el, text, Cx, El};

#[test]
fn hardware_keyboard_change_skips_views_that_only_read_touch() {
    use std::cell::Cell;
    let mut app = TestApp::phone(Cell::new(0), |builds, cx| {
        builds.set(builds.get() + 1);
        el().w(if cx.touch_controls() { 64.0 } else { 32.0 })
    });
    let before = app.state().get();
    app.set_has_hardware_keyboard(true);
    assert_eq!(app.state().get(), before);
}

#[test]
fn hardware_keyboard_changes_rebuild_view_and_memo_without_changing_touch() {
    use std::cell::Cell;
    fn keyboard(builds: &Cell<usize>, cx: &mut Cx<Cell<usize>>) -> El {
        builds.set(builds.get() + 1);
        let present = cx.has_hardware_keyboard();
        let touch = cx.touch_controls();
        crate::memo("commands", 0u32, move || {
            col().child(el().key(if present { "shortcuts" } else { "buttons" })
                .size(if touch { 64.0 } else { 32.0 }, 48.0))
        })
    }
    let mut app = TestApp::tablet(Cell::new(0), keyboard).has_hardware_keyboard(false);
    assert_eq!(app.key("buttons").rect[2], 64.0);
    let before = app.state().get();
    app.set_has_hardware_keyboard(true);
    assert!(app.state().get() > before);
    assert_eq!(app.key("shortcuts").rect[2], 64.0);
    let attached = app.state().get();
    app.set_has_hardware_keyboard(true);
    assert_eq!(app.state().get(), attached);
    app.set_has_hardware_keyboard(false);
    app.key("buttons");
}

fn view(_: &(), _: &mut Cx<()>) -> El {
    col()
        .size(200.0, 200.0)
        .child(
            el().key("parent").size(100.0, 60.0).child(
                el().key("one")
                    .role("button")
                    .label("Open")
                    .size(40.0, 30.0),
            ),
        )
        .child(
            el().key("two")
                .role("button")
                .label("Open")
                .size(40.0, 30.0),
        )
        .child(
            el().key("hidden")
                .role("button")
                .opacity(0.0)
                .size(40.0, 30.0),
        )
        .child(text("Hello").key("text"))
}

#[test]
fn selectors_scope_visibility_and_multiplicity() {
    let app = TestApp::new((200.0, 200.0), (), view);
    let parent = app.query(By::key("parent")).one();
    assert_eq!(app.query(By::role_and_name("button", "Open")).count(), 2);
    assert_eq!(
        app.query(By::role("button").within(&parent))
            .one()
            .key
            .as_deref(),
        Some("one")
    );
    assert_eq!(
        app.query(By::text("Hello")).one().key.as_deref(),
        Some("text")
    );
    assert!(app.query(By::key("hidden")).absent());
    assert_eq!(app.query(By::key("hidden").include_hidden()).count(), 1);
    assert_eq!(
        app.query(By::predicate(|e| e.key.as_deref() == Some("two")))
            .count(),
        1
    );
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        app.query(By::role("button")).one()
    }));
    let message = failure.unwrap_err().downcast::<String>().unwrap();
    assert!(message.contains("found 2"));
    assert!(message.contains("button \"Open\" [one]"));
    assert!(message.contains("button \"Open\" [two]"));
    assert!(!message.contains("hidden"));
}

#[test]
fn missing_action_shows_the_actual_names_and_flags_hidden_controls() {
    let app = TestApp::new((200.0, 200.0), (), view);
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        app.query(By::role_and_name("button", "Save")).one()
    }));
    let message = failure.unwrap_err().downcast::<String>().unwrap();
    assert!(message.contains("button \"Open\" [one]"));
    assert!(message.contains("[hidden] (hidden or offscreen)"));
    assert!(!message.contains("Hello"));
}

#[test]
fn settle_timeout_reports_scheduled_wake() {
    fn timer(_: &(), _: &mut Cx<()>) -> El {
        el().size(50.0, 50.0)
            .on_mount(|_: &mut (), tx| tx.wake_after(std::time::Duration::from_secs(10)))
    }
    let mut app = TestApp::new((100.0, 100.0), (), timer);
    let error = app
        .pump_and_settle(std::time::Duration::from_millis(20))
        .unwrap_err();
    assert!(
        error.reasons.iter().any(|reason| reason.contains("wake")),
        "{error}"
    );
}

#[test]
fn click_drives_selected_button() {
    fn button(_: &usize, _: &mut Cx<usize>) -> El {
        el().key("action")
            .role("button")
            .label("Run")
            .size(80.0, 40.0)
            .on_press(|count: &mut usize| *count += 1)
    }
    let mut app = TestApp::new((100.0, 100.0), 0, button);
    app.click(By::role_and_name("button", "Run"));
    assert_eq!(*app.state(), 1);
}

#[test]
fn role_and_name_uses_accessibility_labelled_by() {
    fn labelled(_: &(), _: &mut Cx<()>) -> El {
        col()
            .size(200.0, 100.0)
            .child(text("Launch").key("heading"))
            .child(
                el().key("launch")
                    .role("button")
                    .labelled_by("heading")
                    .size(80.0, 40.0),
            )
    }
    let app = TestApp::new((200.0, 100.0), (), labelled);
    assert_eq!(
        app.query(By::role_and_name("button", "Launch"))
            .one()
            .key
            .as_deref(),
        Some("launch")
    );
}

#[test]
fn names_and_actions_use_element_identity_without_unique_keys() {
    fn view(_: &Vec<&'static str>, _: &mut Cx<Vec<&'static str>>) -> El {
        col()
            .size(200.0, 200.0)
            .child(text("Unkeyed name").key("unkeyed-label"))
            .child(
                el().role("button")
                    .labelled_by("unkeyed-label")
                    .size(80.0, 30.0)
                    .on_press(|events: &mut Vec<&'static str>| events.push("unkeyed")),
            )
            .child(
                col().child(text("First name").key("first-label")).child(
                    el().key("duplicate")
                        .role("button")
                        .labelled_by("first-label")
                        .size(80.0, 30.0)
                        .on_press(|events: &mut Vec<&'static str>| events.push("first")),
                ),
            )
            .child(
                col().child(text("Second name").key("second-label")).child(
                    el().key("duplicate")
                        .role("button")
                        .labelled_by("second-label")
                        .size(80.0, 30.0)
                        .on_press(|events: &mut Vec<&'static str>| events.push("second")),
                ),
            )
    }
    let mut app = TestApp::new((200.0, 200.0), Vec::new(), view);
    for name in ["Unkeyed name", "First name", "Second name"] {
        assert_eq!(
            app.query(By::role_and_name("button", name)).count(),
            1,
            "{name}"
        );
        assert!(app.invoke_a11y_action(
            By::role_and_name("button", name),
            accesskit::Action::Click,
            None
        ));
    }
    assert_eq!(app.state().as_slice(), &["unkeyed", "first", "second"]);
    assert!(!app.invoke_a11y_action(
        By::role_and_name("button", "Second name"),
        accesskit::Action::Expand,
        None
    ));
}

#[test]
fn queries_clip_to_viewport_and_click_visible_portion() {
    fn view(_: &usize, _: &mut Cx<usize>) -> El {
        el().size(200.0, 200.0)
            .child(
                el().key("outside")
                    .absolute(120.0, 0.0)
                    .size(20.0, 20.0)
                    .rotate(0.4),
            )
            .child(
                el().key("corner")
                    .absolute(100.0, 100.0)
                    .size(40.0, 40.0)
                    .rotate(std::f32::consts::FRAC_PI_4),
            )
            .child(
                el().key("partial")
                    .absolute(80.0, 10.0)
                    .size(80.0, 40.0)
                    .on_press(|count: &mut usize| *count += 1),
            )
    }
    let mut app = TestApp::new((100.0, 100.0), 0, view);
    assert!(app.query(By::key("outside")).absent());
    assert!(app.query(By::key("corner")).absent());
    assert_eq!(app.query(By::key("outside").include_hidden()).count(), 1);
    app.click(By::key("partial"));
    assert_eq!(*app.state(), 1);
}

#[test]
fn rotated_clip_uses_the_visible_polygon() {
    fn view(_: &usize, _: &mut Cx<usize>) -> El {
        el().size(150.0, 150.0).child(
            el().absolute(50.0, 50.0)
                .size(40.0, 40.0)
                .rotate(std::f32::consts::FRAC_PI_4)
                .clip_rounded(0.0)
                .child(
                    el().key("inside")
                        .absolute(30.0, 10.0)
                        .size(20.0, 20.0)
                        .on_press(|count: &mut usize| *count += 1),
                )
                .child(el().key("outside").absolute(45.0, 0.0).size(10.0, 10.0)),
        )
    }
    let mut app = TestApp::new((150.0, 150.0), 0, view);
    assert!(app.query(By::key("outside")).absent());
    assert_eq!(app.query(By::key("outside").include_hidden()).count(), 1);
    app.click(By::key("inside"));
    assert_eq!(*app.state(), 1);
}

#[test]
fn semantic_flow_focuses_types_and_submits() {
    #[derive(Default)]
    struct Form {
        edit: crate::TextEdit,
        submitted: String,
    }
    fn view(state: &Form, _: &mut Cx<Form>) -> El {
        col()
            .size(200.0, 100.0)
            .child(
                crate::text_input(&state.edit, crate::TextStyle::new(14.0, 400.0))
                    .role("textbox")
                    .label("Name")
                    .single_line()
                    .size(180.0, 40.0)
                    .on_edit(|state: &mut Form| &mut state.edit),
            )
            .child(
                el().role("button")
                    .label("Submit")
                    .size(100.0, 40.0)
                    .on_press(|state: &mut Form| state.submitted = state.edit.text.clone()),
            )
    }
    let mut app = TestApp::new((200.0, 100.0), Form::default(), view);
    app.click(By::role_and_name("textbox", "Name"));
    app.type_text("Hobel");
    app.press_key(crate::Key::Backspace);
    app.type_text("l");
    app.click(By::role_and_name("button", "Submit"));
    assert_eq!(app.state().submitted, "Hobel");
}

#[test]
fn settle_timeout_lists_each_timer() {
    fn timers(_: &(), _: &mut Cx<()>) -> El {
        el().size(50.0, 50.0).on_mount(|_: &mut (), tx| {
            tx.wake_after(std::time::Duration::from_secs(3));
            tx.wake_after(std::time::Duration::from_secs(7));
        })
    }
    let mut app = TestApp::new((100.0, 100.0), (), timers);
    let error = app
        .pump_and_settle(std::time::Duration::from_millis(20))
        .unwrap_err();
    assert!(
        error
            .reasons
            .iter()
            .any(|reason| reason.contains("timer at 3.000")),
        "{error}"
    );
    assert!(
        error
            .reasons
            .iter()
            .any(|reason| reason.contains("timer at 7.000")),
        "{error}"
    );
}

#[test]
fn settle_timeout_identifies_active_loop() {
    fn spinning(_: &(), _: &mut Cx<()>) -> El {
        el().key("spinner")
            .size(30.0, 30.0)
            .fill(crate::Color::WHITE)
            .looping(crate::LoopSpec::rotation(1.0))
    }
    let mut app = TestApp::new((100.0, 100.0), (), spinning);
    let error = app
        .pump_and_settle(std::time::Duration::from_millis(30))
        .unwrap_err();
    assert!(
        error
            .reasons
            .iter()
            .any(|reason| reason.contains("active loop") && reason.contains("spinner")),
        "{error}"
    );
}

#[test]
fn overlapping_targets_send_pointer_to_topmost_element() {
    fn layers(_: &Vec<&'static str>, _: &mut Cx<Vec<&'static str>>) -> El {
        el().size(100.0, 100.0)
            .child(
                el().key("bottom")
                    .size(80.0, 80.0)
                    .on_press(|events: &mut Vec<&'static str>| events.push("bottom")),
            )
            .child(
                el().key("top")
                    .absolute(0.0, 0.0)
                    .size(80.0, 80.0)
                    .on_press(|events: &mut Vec<&'static str>| events.push("top")),
            )
    }
    let mut app = TestApp::new((100.0, 100.0), Vec::new(), layers);
    app.tap_point(20.0, 20.0);
    assert_eq!(app.state().as_slice(), &["top"]);
}

#[test]
fn second_primary_press_transfers_capture_to_the_new_target() {
    #[derive(Default)]
    struct State {
        first: usize,
        second: usize,
    }
    fn buttons(_: &State, _: &mut Cx<State>) -> El {
        crate::row()
            .size(200.0, 40.0)
            .child(
                el().key("first")
                    .size(100.0, 40.0)
                    .on_press(|s: &mut State| s.first += 1),
            )
            .child(
                el().key("second")
                    .size(100.0, 40.0)
                    .on_press(|s: &mut State| s.second += 1),
            )
    }
    let mut app = TestApp::new((200.0, 40.0), State::default(), buttons);
    app.runtime_mut().pointer_move(20.0, 20.0);
    app.runtime_mut().pointer_down(20.0, 20.0);
    app.runtime_mut().pointer_move(150.0, 20.0);
    app.runtime_mut().pointer_down(150.0, 20.0);
    app.runtime_mut().pointer_up(150.0, 20.0);
    app.tick();
    assert_eq!((app.state().first, app.state().second), (0, 1));
}

#[test]
fn modal_traps_keyboard_focus_and_blocks_background_pointer() {
    #[derive(Default)]
    struct State {
        open: bool,
        presses: usize,
    }
    fn view(state: &State, _: &mut Cx<State>) -> El {
        let mut root = col().child(
            el().key("opener")
                .role("button")
                .label("Open")
                .focusable(true)
                .size(80.0, 30.0)
                .on_press(|s: &mut State| {
                    s.presses += 1;
                    s.open = true;
                }),
        );
        if state.open {
            root = root.child(
                col()
                    .key("modal")
                    .absolute(100.0, 0.0)
                    .size(100.0, 100.0)
                    .modal_trap()
                    .child(
                        el().key("first")
                            .role("button")
                            .label("First")
                            .focusable(true)
                            .size(80.0, 30.0),
                    )
                    .child(
                        el().key("second")
                            .role("button")
                            .label("Second")
                            .focusable(true)
                            .size(80.0, 30.0),
                    ),
            );
        }
        root
    }
    let mut app = TestApp::new((300.0, 200.0), State::default(), view);
    app.runtime_mut().set_full_keyboard_access(true);
    app.click(By::key("opener"));
    assert_eq!(app.state().presses, 1);
    for _ in 0..4 {
        app.press_key(crate::Key::Tab);
        let focused = app.elements().into_iter().find(|e| e.focused).unwrap();
        assert!(matches!(focused.key.as_deref(), Some("first" | "second")));
    }
    let opener = app.query(By::key("opener")).one();
    app.tap_point(opener.rect[0] + 10.0, opener.rect[1] + 10.0);
    assert_eq!(app.state().presses, 1);
}

#[test]
fn unmounted_drag_target_receives_one_cancelled_release() {
    struct State {
        show: bool,
        releases: Vec<bool>,
    }
    fn view(state: &State, _: &mut Cx<State>) -> El {
        let page = state.show.then(|| {
            col().key("page").size(300.0, 300.0).on_edge_drag(
                crate::SwipeEdge::Left,
                20.0,
                |state: &mut State, drag: &mut crate::Drag, _| {
                    if drag.phase == crate::Phase::Up {
                        state.releases.push(drag.cancelled());
                    }
                },
            )
        });
        el().w_full().h_full().children(page)
    }
    let mut app = TestApp::new(
        (300.0, 300.0),
        State {
            show: true,
            releases: Vec::new(),
        },
        view,
    );
    app.runtime_mut()
        .touch(1, crate::TouchPhase::Started, 5.0, 100.0, 0.0);
    app.runtime_mut()
        .touch(1, crate::TouchPhase::Moved, 40.0, 100.0, 0.02);
    app.tick();
    app.runtime_mut().update(|state, _| state.show = false);
    app.tick();
    app.tick();
    assert_eq!(app.state().releases, [true]);
    app.runtime_mut()
        .touch(1, crate::TouchPhase::Ended, 40.0, 100.0, 0.05);
    app.tick();
    assert_eq!(app.state().releases, [true]);

    let mut app = TestApp::new(
        (300.0, 300.0),
        State {
            show: true,
            releases: Vec::new(),
        },
        view,
    );
    app.runtime_mut()
        .touch(2, crate::TouchPhase::Started, 5.0, 100.0, 0.0);
    app.runtime_mut()
        .touch(2, crate::TouchPhase::Moved, 40.0, 100.0, 0.02);
    app.tick();
    app.runtime_mut().cancel_pointer();
    app.tick();
    assert_eq!(app.state().releases, [true]);
    app.runtime_mut()
        .touch(2, crate::TouchPhase::Ended, 40.0, 100.0, 0.05);
    app.tick();
    assert_eq!(app.state().releases, [true]);
}

#[test]
fn clipped_out_elements_require_include_hidden() {
    fn clipped(_: &(), _: &mut Cx<()>) -> El {
        el().size(200.0, 200.0).child(
            el().size(40.0, 40.0)
                .clip_rounded(0.0)
                .child(el().key("outside").absolute(80.0, 0.0).size(20.0, 20.0)),
        )
    }
    let app = TestApp::new((200.0, 200.0), (), clipped);
    assert!(
        app.query(By::key("outside")).absent(),
        "{:#?}",
        app.elements()
    );
    assert_eq!(app.query(By::key("outside").include_hidden()).count(), 1);
}
