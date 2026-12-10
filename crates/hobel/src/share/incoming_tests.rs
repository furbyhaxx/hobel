use crate::{el, App, AppSpec, FileHandle, Tx};

use super::{Inbox, SharedContent};

fn app() -> App<Vec<String>> {
    App::new(AppSpec::new(
        "share",
        (120., 120.),
        Vec::<String>::new,
        |_, _| el(),
    ))
    .on_receive_share(|seen, content, _| {
        assert_eq!(content.subject(), Some("subject"));
        assert_eq!(content.mime(), Some("text/plain"));
        assert_eq!(content.files()[0].read_bytes().unwrap(), b"payload");
        seen.push(content.text().unwrap().into());
    })
}

fn content(text: &str) -> SharedContent {
    SharedContent {
        text: Some(text.into()),
        subject: Some("subject".into()),
        mime: Some("text/plain".into()),
        files: vec![FileHandle::from_bytes("file.txt", b"payload".to_vec())],
    }
}

fn drain(app: &App<Vec<String>>) -> Vec<String> {
    let mut seen = Vec::new();
    for update in app.shared.take_updates() {
        update(&mut seen, &mut Tx::default());
    }
    seen
}

#[test]
fn incoming_share_drains_cold_launch_in_order_then_routes_to_the_first_live_listener() {
    let inbox = Box::leak(Box::new(Inbox::new()));
    inbox.receive(content("launch"));
    inbox.receive(content("before-ready"));
    let first = app();
    let second = app();
    let listener = inbox.listen(
        first.shared.on_receive_share.lock().unwrap().unwrap(),
        first.handle(),
    );
    let second_listener = inbox.listen(
        second.shared.on_receive_share.lock().unwrap().unwrap(),
        second.handle(),
    );
    inbox.settle();
    inbox.receive(content("live"));
    assert_eq!(drain(&first), ["launch", "before-ready", "live"]);
    assert!(drain(&second).is_empty());
    drop(listener);
    inbox.receive(content("next"));
    assert_eq!(drain(&second), ["next"]);
    drop(second_listener);
    inbox.receive(content("dropped"));
    inbox.begin_launch();
    inbox.receive(content("recreation"));
    let _listener = inbox.listen(
        first.shared.on_receive_share.lock().unwrap().unwrap(),
        first.handle(),
    );
    assert_eq!(drain(&first), ["recreation"]);
}
