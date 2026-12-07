use std::cell::Cell;
use std::rc::Rc;

use super::{share_text, ShareRequest, ShareResult};

#[test]
fn share_request_builders_trim_empty_optional_fields() {
    let req = ShareRequest::text("Hello")
        .title("Share note")
        .subject("Meeting notes");
    assert_eq!(req.text_content(), "Hello");
    assert_eq!(req.title_text(), Some("Share note"));
    assert_eq!(req.subject_text(), Some("Meeting notes"));

    let cleared = req.title("").subject("");
    assert_eq!(cleared.title_text(), None);
    assert_eq!(cleared.subject_text(), None);
}

#[test]
fn share_request_validation_rejects_empty_and_nul() {
    assert!(ShareRequest::text("").validate().is_err());
    assert!(ShareRequest::text("bad\0text").validate().is_err());
    assert!(ShareRequest::text("ok")
        .title("bad\0title")
        .validate()
        .is_err());
    assert!(ShareRequest::text("ok")
        .subject("bad\0subject")
        .validate()
        .is_err());
    assert!(ShareRequest::text("valid text")
        .title("Title")
        .subject("Subj")
        .validate()
        .is_ok());
}

#[test]
fn share_then_reports_failed_on_invalid_and_unsupported_in_tests() {
    assert!(!ShareRequest::is_supported());

    let got = Rc::new(Cell::new(None));
    let slot = Rc::clone(&got);
    share_text("", move |res| slot.set(Some(res)));
    assert!(matches!(got.take(), Some(ShareResult::Failed(_))));

    let slot = Rc::clone(&got);
    ShareRequest::text("hello world").share_then(move |res| slot.set(Some(res)));
    let res = got.take().unwrap();
    assert_eq!(res, ShareResult::Unsupported);
    assert!(!res.is_shared());
    assert!(!res.is_supported());
}

#[test]
fn tx_share_methods_delegate_cleanly() {
    let mut tx = crate::Tx::default();
    tx.share_text("hello");
    tx.share(ShareRequest::text("hello").title("Title"));

    let got = Rc::new(Cell::new(None));
    let slot = Rc::clone(&got);
    tx.share_then(ShareRequest::text("hello"), move |res| slot.set(Some(res)));
    assert_eq!(got.take(), Some(ShareResult::Unsupported));
}
