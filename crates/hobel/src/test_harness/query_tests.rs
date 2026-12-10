use super::{By, TestApp};
use crate::{col, el, text, Cx, El};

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
    assert!(failure.is_err());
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
fn click_by_drives_selected_button() {
    fn button(_: &usize, _: &mut Cx<usize>) -> El {
        el().key("action")
            .role("button")
            .label("Run")
            .size(80.0, 40.0)
            .on_press(|count: &mut usize| *count += 1)
    }
    let mut app = TestApp::new((100.0, 100.0), 0, button);
    app.click_by(By::role_and_name("button", "Run"));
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
