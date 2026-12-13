use super::*;

#[test]
fn card_limits_are_checked_before_dispatch() {
    let card = Card::new("Title", "Open", "app://open");
    assert!(card
        .clone()
        .row("one", "app://1")
        .row("two", "app://2")
        .row("three", "app://3")
        .value()
        .is_ok());
    assert!(card
        .clone()
        .row("1", "a")
        .row("2", "b")
        .row("3", "c")
        .row("4", "d")
        .value()
        .is_err());
    assert!(Card::new("é".repeat(8192), "Open", "app://open")
        .value()
        .is_err());
    assert!(card.row("", "app://1").value().is_err());
}

#[test]
fn exact_serialized_limit_is_accepted() {
    let empty_title = Card::new("x", "Open", "app://open");
    let overhead = empty_title.value().unwrap().to_string().len() - 1;
    assert!(
        Card::new("x".repeat(16 * 1024 - overhead), "Open", "app://open")
            .value()
            .is_ok()
    );
    assert!(
        Card::new("x".repeat(16 * 1024 - overhead + 1), "Open", "app://open")
            .value()
            .is_err()
    );
}

#[test]
fn bad_kinds_and_instance_ids_fail_before_transport() {
    for kind in ["", "Sessions", "1widget", "bad-name", &"x".repeat(49)] {
        let (tx, rx) = std::sync::mpsc::channel();
        clear(kind, move |result| tx.send(result).unwrap());
        assert!(matches!(rx.recv().unwrap(), Err(Error::Invalid(_))));
    }
    let (tx, rx) = std::sync::mpsc::channel();
    clear_instance("sessions", 0, move |result| tx.send(result).unwrap());
    assert!(matches!(rx.recv().unwrap(), Err(Error::Invalid(_))));
}
