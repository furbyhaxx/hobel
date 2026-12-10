use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

#[test]
fn subscriptions_only_wake_for_changed_snapshots_and_stop_on_drop() {
    let mut monitor = Monitor::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let listener = calls.clone();
    let subscription = monitor.subscribe(move || {
        listener.fetch_add(1, Ordering::Relaxed);
    });
    let offline = android_status(false, 1, false);
    for status in [NetworkStatus::default(), offline, offline] {
        for wake in monitor.update(status) {
            wake();
        }
    }
    assert_eq!(monitor.status, offline);
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    drop(subscription);
    assert!(monitor.update(NetworkStatus::default()).is_empty());
}

#[test]
fn captive_network_is_not_online_and_keeps_its_transport() {
    assert_eq!(
        android_status(false, 2, true),
        NetworkStatus {
            online: false,
            kind: NetworkKind::Wifi,
            metered: true
        }
    );
    assert_eq!(
        portal_status(true, true, 3),
        NetworkStatus {
            online: false,
            kind: NetworkKind::Unknown,
            metered: true
        }
    );
    assert!(portal_status(true, false, 4).online());
    assert_eq!(android_status(false, 0, true), NetworkStatus::default());
}

#[test]
fn browser_link_quality_does_not_imply_cellular_transport() {
    assert_eq!(
        browser_status(true, None, Some("4g"), true),
        NetworkStatus {
            online: true,
            kind: NetworkKind::Other,
            metered: true
        }
    );
    assert_eq!(
        browser_status(false, Some("wifi"), Some("4g"), true).kind(),
        NetworkKind::None
    );
    assert_eq!(
        browser_status(true, Some("cellular"), None, false).kind(),
        NetworkKind::Cellular
    );
}

#[test]
fn tests_report_unknown_without_contacting_the_system() {
    assert_eq!(current(), NetworkStatus::default());
    assert!(current().online());
}
