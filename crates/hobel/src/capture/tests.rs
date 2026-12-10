use std::cell::RefCell;
use std::rc::Rc;

use super::*;

#[test]
fn capture_defaults_to_back_camera_and_can_prefer_front_camera() {
    let back = CaptureOptions::new();
    let front = back.facing(CameraFacing::Front);
    assert_eq!(back.camera_facing(), CameraFacing::Back);
    assert_eq!(front.camera_facing(), CameraFacing::Front);
}

#[test]
fn capture_headless_replies_once_without_opening_camera() {
    let results = Rc::new(RefCell::new(Vec::new()));
    let observed = results.clone();
    Tx::default().capture_photo(CaptureOptions::default(), move |result| {
        observed.borrow_mut().push(result)
    });
    assert!(matches!(
        &results.borrow()[..],
        [CaptureResult::Unsupported]
    ));
}

#[test]
fn capture_android_distinguishes_cancellation_denial_and_missing_camera() {
    for (status, expected) in [(1, "cancelled"), (2, "denied"), (3, "unsupported")] {
        let kind = match android_result(status, None, None) {
            CaptureResult::Cancelled => "cancelled",
            CaptureResult::Denied => "denied",
            CaptureResult::Unsupported => "unsupported",
            unexpected => panic!("{unexpected:?}"),
        };
        assert_eq!(kind, expected);
    }
    assert!(matches!(
        android_result(0, None, None),
        CaptureResult::Failed(_)
    ));
    assert!(
        matches!(android_result(4, None, Some("disk full".into())), CaptureResult::Failed(msg) if msg == "disk full")
    );
    let handle = FileHandle::from_bytes("photo.jpg", vec![1, 2, 3]).with_mime("image/jpeg");
    let CaptureResult::Captured(photo) = android_result(0, Some(handle), None) else {
        panic!("expected a photo");
    };
    assert_eq!(photo.mime(), Some("image/jpeg"));
    assert_eq!(photo.read_bytes().unwrap(), [1, 2, 3]);
}
