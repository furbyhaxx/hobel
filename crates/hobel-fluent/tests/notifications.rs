//! Verify inline notice semantics and transient actions through the normal runtime.

use hobel::accesskit::{Action, Live, Role};
use hobel::{Cx, El, Env, Runtime, Tx, col, el};
use hobel_fluent::{
    Button, FluentTheme, InfoBadge, InfoBar, NoticeIntent, ToastNotice, ToastQueue, Toaster,
};

#[derive(Default)]
struct State {
    toasts: ToastQueue<Self>,
    dismissed: bool,
    undo_runs: u32,
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let theme = FluentTheme::for_window(cx);
    let kit = theme.kit(cx.system_dark());
    let mut body = col()
        .w_full()
        .padding(8.0)
        .gap(6.0)
        .child(Button::new("origin", "Original control").build(&theme, |_: &mut State, _| {}))
        .child(InfoBadge::count(127, "127 unread notes").attach(
            el().key("inbox").role("group").label("Notebook inbox"),
            &theme,
        ));
    for (title, intent) in [
        ("Local session", NoticeIntent::Info),
        ("Notes indexed", NoticeIntent::Success),
        ("Offline changes", NoticeIntent::Warning),
        ("File unavailable", NoticeIntent::Error),
    ] {
        if s.dismissed && intent == NoticeIntent::Info {
            continue;
        }
        let mut bar = InfoBar::new(title, title)
            .intent(intent)
            .body("Supporting detail");
        if intent == NoticeIntent::Info {
            bar = bar.on_dismiss(|s: &mut State, _| s.dismissed = true);
        }
        body = body.child(bar.build(&theme, cx));
    }
    hobel_kit::root(
        body,
        [Toaster::new("notices", "Notifications").build(
            &s.toasts,
            &theme,
            &kit,
            |s: &mut State| &mut s.toasts,
        )],
    )
}

fn mount() -> Runtime<State> {
    let mut rt = Runtime::new(State::default(), view, (340.0, 620.0), Env::new(true, 1.0));
    rt.poll = Some(|s: &mut State, now, tx| s.toasts.poll(now, tx));
    rt.frame(0.0);
    rt
}

fn el_rect(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some(key) && !el.exiting)
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}

fn advance(rt: &mut Runtime<State>, frames: usize) {
    for _ in 0..frames {
        rt.frame(1.0 / 60.0);
    }
}

fn action_toast(rt: &mut Runtime<State>) -> u64 {
    let mut id = 0;
    rt.update(|s, tx| {
        id = s.toasts.show(
            "archive",
            ToastNotice::new("Note archived")
                .body("River walk")
                .intent(NoticeIntent::Info)
                .return_focus("origin")
                .dismissible(true)
                .action("Undo", |s: &mut State, _| s.undo_runs += 1)
                .duration(Some(0.5)),
            tx,
        );
    });
    advance(rt, 1);
    rt.settle_all();
    advance(rt, 1);
    id
}

#[test]
fn inline_intent_and_badge_are_named_and_dismissible() {
    let mut rt = mount();
    let tree = rt.accessibility_tree();
    for (name, role, priority) in [
        ("Local session", Role::Status, Live::Polite),
        ("Notes indexed", Role::Status, Live::Polite),
        ("Offline changes", Role::Alert, Live::Assertive),
        ("File unavailable", Role::Alert, Live::Assertive),
    ] {
        let (_, node) = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some(name) && node.role() == role)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(node.live(), Some(priority));
    }
    let (_, badge) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("inbox"))
        .expect("inbox");
    assert_eq!(badge.label(), Some("Notebook inbox"));
    assert_eq!(badge.description(), Some("127 unread notes"));
    assert!(
        rt.elements()
            .iter()
            .any(|el| el.text.as_deref() == Some("99+"))
    );
    assert!(rt.accessibility_action("Local session-dismiss", Action::Click, None));
    rt.frame(0.016);
    assert!(rt.state.dismissed);
}

#[test]
fn expiry_pauses_for_hover_and_focus_and_resumes_after_both_leave() {
    let mut rt = mount();
    let id = action_toast(&mut rt);
    let key = format!("notices-{id}-action");
    let [x, y, w, h] = el_rect(&rt, &key);
    rt.pointer_move(x + w * 0.5, y + h * 0.5);
    advance(&mut rt, 2);
    rt.update(|_, tx| {
        assert!(
            tx.is_hovered("notices"),
            "toast action rect {:?}, hovered {:?}",
            [x, y, w, h],
            tx.hovered()
        )
    });
    advance(&mut rt, 70);
    assert_eq!(rt.state.toasts.entries().len(), 1, "pointer pause");
    rt.update(|_, tx| tx.focus(key, true));
    advance(&mut rt, 2);
    rt.pointer_move(6.0, 4.0);
    advance(&mut rt, 70);
    assert_eq!(rt.state.toasts.entries().len(), 1, "focus pause");
    rt.update(|_, tx| tx.focus("origin", true));
    advance(&mut rt, 70);
    assert!(rt.state.toasts.entries().is_empty(), "expiry resumed");
    assert_eq!(rt.state.undo_runs, 0);
}

#[test]
fn an_action_is_consumed_and_explicit_dismissal_restores_focus() {
    let mut rt = mount();
    let id = action_toast(&mut rt);
    assert!(rt.accessibility_action(&format!("notices-{id}-action"), Action::Click, None));
    rt.frame(0.016);
    rt.update(|s, tx| assert!(s.toasts.take_action(id, tx).is_none()));
    assert_eq!(rt.state.undo_runs, 1);
    assert!(rt.state.toasts.entries().is_empty());
    let id = action_toast(&mut rt);
    let close = format!("notices-{id}-dismiss");
    rt.update(|_, tx| tx.focus(close.clone(), true));
    rt.frame(0.016);
    assert!(rt.accessibility_action(&close, Action::Click, None));
    rt.frame(0.016);
    assert!(
        rt.elements()
            .iter()
            .any(|el| el.key.as_deref() == Some("origin") && el.focused)
    );
    assert_eq!(rt.state.undo_runs, 1);
    assert!(rt.state.toasts.entries().is_empty());
}

fn show(rt: &mut Runtime<State>, key: &str, title: &str) {
    rt.update(|s, tx: &mut Tx| {
        s.toasts
            .show(key, ToastNotice::new(title).duration(Some(0.25)), tx);
    });
    rt.frame(0.016);
    assert!(rt.accessibility_tree().nodes.iter().any(|(_, n)| {
        n.label()
            .is_some_and(|label| label.trim_end_matches('\u{200b}') == title)
            && n.live() == Some(Live::Polite)
    }));
}

#[test]
fn actionless_notices_announce_successive_updates_expire_and_bound_the_stack() {
    let mut rt = mount();
    show(&mut rt, "sync", "Sync started");
    show(&mut rt, "sync", "Sync complete");
    show(&mut rt, "sync", "Sync complete");
    assert_eq!(rt.state.toasts.entries().len(), 1);
    assert!(!rt.elements().iter().any(|el| {
        el.key
            .as_deref()
            .is_some_and(|key| key.starts_with("notices-") && el.focusable)
    }));
    for index in 1..=4 {
        show(&mut rt, &index.to_string(), &format!("Update {index}"));
    }
    assert_eq!(rt.state.toasts.entries().len(), 4);
    advance(&mut rt, 40);
    assert!(rt.state.toasts.entries().is_empty());
}
