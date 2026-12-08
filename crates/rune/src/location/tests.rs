use std::cell::RefCell;
use std::rc::Rc;

use super::*;

#[test]
fn location_headless_and_invalid_timeouts_reply_without_a_provider() {
    let mut tx = Tx::default();
    let results = Rc::new(RefCell::new(Vec::new()));
    for request in [
        LocationRequest::new(),
        LocationRequest::new().timeout(Duration::from_nanos(999_999)),
        LocationRequest::new().timeout(Duration::from_millis(u64::from(u32::MAX) + 1)),
        LocationRequest::new()
            .accuracy(LocationAccuracy::Fine)
            .timeout(Duration::from_millis(1)),
    ] {
        let observed = results.clone();
        tx.request_location(request, move |result| observed.borrow_mut().push(result));
    }
    assert!(matches!(
        &results.borrow()[..],
        [
            LocationResult::Unsupported,
            LocationResult::Failed(_),
            LocationResult::Failed(_),
            LocationResult::Unsupported
        ]
    ));
}

#[test]
fn location_android_fix_validates_coordinates_and_optional_measurements() {
    let LocationResult::Fix(fix) = android_result(0, 90.0, -180.0, 3.5, -1.0, 123, None) else {
        panic!("expected a fix");
    };
    assert_eq!((fix.latitude(), fix.longitude()), (90.0, -180.0));
    assert_eq!(fix.accuracy_m(), Some(3.5));
    assert_eq!(fix.altitude_m(), Some(-1.0));
    assert_eq!(fix.timestamp_ms(), Some(123));
    let LocationResult::Fix(fix) = android_result(0, 1.0, 2.0, -1.0, f64::NAN, -1, None) else {
        panic!("expected a fix");
    };
    assert_eq!(
        (fix.accuracy_m(), fix.altitude_m(), fix.timestamp_ms()),
        (None, None, None)
    );
    for (lat, lon) in [(91.0, 0.0), (0.0, -181.0), (f64::NAN, 0.0)] {
        assert!(matches!(
            android_result(0, lat, lon, 1.0, 0.0, 0, None),
            LocationResult::Failed(_)
        ));
    }
}

#[test]
fn location_android_distinguishes_unavailable_denied_unsupported_and_timed_out() {
    for (status, expected) in [
        (1, LocationResult::Denied),
        (2, LocationResult::Unavailable),
        (3, LocationResult::Unsupported),
        (
            4,
            LocationResult::Failed("location request timed out".into()),
        ),
        (5, LocationResult::Failed("provider failed".into())),
    ] {
        assert_eq!(
            android_result(
                status,
                0.0,
                0.0,
                0.0,
                0.0,
                0,
                Some("provider failed".into())
            ),
            expected
        );
    }
}
