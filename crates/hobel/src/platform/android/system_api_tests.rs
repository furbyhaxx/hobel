use std::sync::Arc;

use crate::open_url::incoming::Inbox;
use crate::{el, open_window, App, AppSpec, WindowSpec};

use super::machine::Presentation;
use super::stack::PageStack;

#[test]
fn keep_awake_follows_the_top_visible_page_and_runtime_changes() {
    static INBOX: Inbox = Inbox::new();
    let mut stack = PageStack::new(Arc::new(|| {}), &INBOX);
    let spec = AppSpec::new(
        "Main",
        (360.0, 800.0),
        || (),
        |_, _| {
            el().key("sleep")
                .size(100.0, 100.0)
                .on_press_tx(|_: &mut (), tx| tx.set_keep_awake(false))
        },
    );
    stack.set_initial(vec![WindowSpec::from_app(
        "main",
        App::new(spec).keep_awake(true),
    )
    .into()]);
    stack.step_top_frame(0.0);
    assert!(stack.keeps_awake());
    assert!(stack.top_runtime_core().unwrap().host.keep_awake);

    stack.set_presentation(Presentation::Hidden);
    assert!(!stack.keeps_awake());
    stack.set_presentation(Presentation::Focused);
    assert!(stack.keeps_awake());

    let overlay = open_window(WindowSpec::new(
        "overlay",
        AppSpec::new("Overlay", (360.0, 800.0), || (), |_, _| el()),
    ));
    stack.pump();
    assert!(!stack.keeps_awake());
    overlay.set_keep_awake(true);
    stack.pump();
    assert!(stack.keeps_awake());
    overlay.set_keep_awake(false);
    stack.pump();
    assert!(!stack.keeps_awake());
    stack.handle_back();
    assert!(stack.keeps_awake());

    assert!(stack.tap_top("sleep"));
    assert!(!stack.keeps_awake());
    assert!(!stack.top_runtime_core().unwrap().host.keep_awake);
}
