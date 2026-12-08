use std::sync::atomic::{AtomicU32, Ordering};

use super::{cancel, on_run, schedule, BackgroundError, BackgroundTask, Handler};

#[test]
fn background_jobs_check_android_limits_before_scheduling() {
    let mut task = BackgroundTask {
        id: 1,
        interval_mins: 15,
        require_network: false,
        require_unmetered: true,
        require_charging: false,
        persisted: false,
    };
    assert_eq!(task.validate(), Ok((1, 900_000)));
    assert_eq!(schedule(task), Err(BackgroundError::Unsupported));
    assert_eq!(cancel(task.id), Err(BackgroundError::Unsupported));
    task.interval_mins -= 1;
    assert!(matches!(
        schedule(task),
        Err(BackgroundError::InvalidTask(_))
    ));
    assert!(matches!(
        cancel(u32::MAX),
        Err(BackgroundError::InvalidTask(_))
    ));
}

#[test]
fn background_job_dispatch_does_not_run_without_a_handler_and_can_replace_it() {
    static SEEN: AtomicU32 = AtomicU32::new(0);
    assert_eq!(on_run(|_| {}), Err(BackgroundError::Unsupported));
    let handler = Handler::default();
    assert!(!handler.run(7));
    handler.set(|id| SEEN.store(id, Ordering::Relaxed));
    assert!(handler.run(7));
    assert_eq!(SEEN.load(Ordering::Relaxed), 7);
    handler.set(|id| {
        SEEN.fetch_add(id, Ordering::Relaxed);
    });
    assert!(handler.run(3));
    assert_eq!(SEEN.load(Ordering::Relaxed), 10);
}
