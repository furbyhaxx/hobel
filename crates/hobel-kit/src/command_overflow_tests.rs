use super::*;

#[test]
fn respects_exact_fit_and_reserves_the_trigger_only_as_needed() {
    let groups = [OverflowGroup { width: 30.0, priority: 0, pinned: false }; 3];
    assert_eq!(fit_overflow(&groups, 98.0, 4.0, 30.0, false), [true, true, true]);
    assert_eq!(fit_overflow(&groups, 97.0, 4.0, 30.0, false), [true, false, false]);
    assert_eq!(fit_overflow(&groups, 98.0, 4.0, 30.0, true), [true, true, false]);
}

#[test]
fn keeps_order_after_fitting_priorities_and_makes_oversize_items_reachable() {
    let groups = [
        OverflowGroup { width: 70.0, priority: 0, pinned: true },
        OverflowGroup { width: 24.0, priority: 2, pinned: false },
        OverflowGroup { width: 24.0, priority: 2, pinned: false },
    ];
    assert_eq!(fit_overflow(&groups, 60.0, 4.0, 32.0, false), [false, true, false]);
    assert_eq!(fit_overflow(&groups, 108.0, 4.0, 32.0, false), [true, false, false]);
    assert_eq!(fit_overflow(&groups, 0.0, 4.0, 32.0, false), [false, false, false]);
}
