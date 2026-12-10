//! Host tests verifying `App::turn_scope` on Android's `PageStack` / `TypedPage`.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::open_url::incoming::Inbox;
use crate::{App, AppSpec, CloseResponse, Key, KeyEvent, Mods, WindowSpec, col, el, open_window};

use super::super::machine::Presentation;
use super::super::stack::{BackOutcome, PageStack};

#[derive(Clone, Default)]
struct Tracker {
    inside: Arc<AtomicBool>,
    enters: Arc<AtomicUsize>,
    leaves: Arc<AtomicUsize>,
    log: Arc<Mutex<Vec<&'static str>>>,
}

impl Tracker {
    fn enter(&self) {
        assert!(!self.inside.swap(true, Ordering::SeqCst), "turn_scope entered while already inside a turn");
        self.enters.fetch_add(1, Ordering::SeqCst);
    }

    fn leave(&self) {
        assert!(self.inside.swap(false, Ordering::SeqCst), "turn_scope left while not inside a turn");
        self.leaves.fetch_add(1, Ordering::SeqCst);
    }

    fn record(&self, label: &'static str) {
        assert!(self.inside.load(Ordering::SeqCst), "{label} ran outside turn_scope");
        self.log.lock().unwrap().push(label);
    }
}

#[test]
fn android_turn_scope_wraps_frame_input_shared_updates_lifecycle_and_close() {
    let _ = crate::windows::take_opened();
    static INBOX: Inbox = Inbox::new();
    let tracker = Tracker::default();

    #[derive(Default)]
    struct State {
        tracker: Tracker,
        defer_once: bool,
    }

    fn enter(s: &mut State) { s.tracker.enter(); }
    fn leave(s: &mut State) { s.tracker.leave(); }

    let t_root = tracker.clone();
    let root_app = App::new(AppSpec {
        poll: Some(|s: &mut State, _, _| {
            s.tracker.record("poll");
            false
        }),
        on_key: Some(|s: &mut State, ev, _| {
            if ev.key == Key::Escape {
                s.tracker.record("escape");
                true
            } else {
                s.tracker.record("key");
                true
            }
        }),
        ..AppSpec::new("Root", (360.0, 800.0), State::default, |s: &State, _| {
            assert!(s.tracker.inside.load(Ordering::SeqCst), "view ran outside turn_scope");
            col().w_full().h_full().child(
                el().key("btn")
                    .label("Btn")
                    .size(48.0, 48.0)
                    .focusable(true)
                    .on_press(|s: &mut State| s.tracker.record("press")),
            )
        })
    })
    .init(move || State { tracker: t_root, defer_once: false })
    .turn_scope(enter, leave)
    .on_focus(|s, focused, _| s.tracker.record(if focused { "focus" } else { "blur" }))
    .on_visibility(|s, visible, _| s.tracker.record(if visible { "show" } else { "hide" }))
    .on_rest(|s, _| {
        s.tracker.record("rest");
        false
    });
    let root_handle = root_app.handle();

    let mut stack = PageStack::new(Arc::new(|| {}), &INBOX);
    stack.set_viewport((360.0, 800.0), 3.0);
    stack.set_presentation(Presentation::Focused);
    stack.set_initial(vec![WindowSpec::from_app("main", root_app).into()]);

    // Frame (view + poll)
    stack.step_top_frame(0.0);
    // Tap (pointer down/up + frame)
    assert!(stack.tap_top("btn"));
    // Key event
    stack.send_key_top(KeyEvent { key: Key::Enter, mods: Mods::default() });
    // Escape / Back
    assert_eq!(stack.handle_back(), BackOutcome::Consumed);
    // AppHandle::update (drain_shared)
    root_handle.update(|s: &mut State, _| s.tracker.record("shared_update"));
    let _ = stack.pump();
    // Presentation + memory trim (on_rest)
    stack.set_presentation(Presentation::Hidden);
    stack.trim_memory(true, false);

    // Secondary stacked page with on_close_request + on_close
    let t_sub = Tracker::default();
    let t_sub_init = t_sub.clone();
    open_window(
        WindowSpec::from_app(
            "sub",
            App::new(AppSpec::new("Sub", (360.0, 800.0), State::default, |s: &State, _| {
                assert!(s.tracker.inside.load(Ordering::SeqCst), "sub view ran outside turn_scope");
                el().w_full().h_full()
            }))
            .init(move || State { tracker: t_sub_init, defer_once: true })
            .turn_scope(enter, leave)
            .on_close_request(|s, _| {
                s.tracker.record("close_request");
                if s.defer_once {
                    s.defer_once = false;
                    CloseResponse::Defer
                } else {
                    CloseResponse::Close
                }
            })
            .on_close(|s, _| s.tracker.record("close")),
        ),
    );
    assert!(stack.pump());
    stack.step_top_frame(0.0);
    // Back #1 defers via on_close_request, Back #2 closes and runs on_close
    assert_eq!(stack.handle_back(), BackOutcome::Consumed);
    assert_eq!(stack.handle_back(), BackOutcome::Consumed);

    assert!(!tracker.inside.load(Ordering::SeqCst), "root turn_scope left unbalanced");
    assert_eq!(tracker.enters.load(Ordering::SeqCst), tracker.leaves.load(Ordering::SeqCst));
    assert!(tracker.enters.load(Ordering::SeqCst) > 0);
    let root_log = tracker.log.lock().unwrap().clone();
    for expected in ["poll", "press", "key", "escape", "shared_update", "rest"] {
        assert!(root_log.contains(&expected), "missing {expected} in {root_log:?}");
    }

    assert!(!t_sub.inside.load(Ordering::SeqCst), "sub turn_scope left unbalanced");
    assert_eq!(t_sub.enters.load(Ordering::SeqCst), t_sub.leaves.load(Ordering::SeqCst));
    assert_eq!(*t_sub.log.lock().unwrap(), vec!["close_request", "close_request", "close"]);
}
