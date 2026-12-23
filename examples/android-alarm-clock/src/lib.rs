//! An independent Android alarm clock built with Hobel Kit.
#![forbid(unsafe_code)]

mod model;
mod view;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use hobel::alarms::{self, AlarmClock, Entry, When};
use hobel::{App, AppHandle, AppSpec};
use model::Draft;

#[allow(clippy::large_enum_variant, reason = "the app holds a single `Page`, so a box would save nothing")]
enum Page {
    List,
    Editor(Draft),
}

#[derive(Default)]
enum Operation {
    #[default]
    Idle,
    Pending,
}

struct Clock {
    rings: Option<alarms::Subscription>,
    handle: Option<AppHandle<Clock>>,
    page: Page,
    entries: Vec<Entry>,
    operation: Operation,
    status: String,
    next: String,
    exact: String,
    fullscreen: String,
    notifications: String,
    list_request: u64,
    show_key: Option<String>,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            rings: None,
            handle: None,
            page: Page::List,
            entries: Vec::new(),
            operation: Operation::Idle,
            status: String::new(),
            next: String::new(),
            exact: "Checking…".into(),
            fullscreen: "Checking…".into(),
            notifications: "Checking…".into(),
            list_request: 0,
            show_key: None,
        }
    }
}

fn new_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = hobel::time::system_now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("clock-{nanos:x}-{:x}", NEXT.fetch_add(1, Ordering::Relaxed))
}

fn app() -> App<Clock> {
    let app = App::new(AppSpec::new(
        "Alarm Clock",
        (390.0, 844.0),
        Clock::default,
        view::view,
    ));
    let handle = app.handle();
    app.on_ready(move |_| {
        let h = handle.clone();
        handle.update(move |s, tx| {
            let listener = h.clone();
            s.rings = Some(alarms::subscribe(move || {
                listener.update(|s, _| refresh(s))
            }));
            s.handle = Some(h);
            tx.instant();
            refresh(s);
        });
    })
    .on_focus(|s, focused, _| {
        if focused {
            refresh(s);
        } else {
            alarms::stop_preview(|_| {});
        }
    })
    .on_open_url(|s, url, _| {
        if let Some(key) = show_route(url) {
            s.show_key = Some(key.to_owned());
            refresh(s);
        }
    })
}

fn show_route(url: &str) -> Option<&str> {
    let key = url.strip_prefix("hobel-alarm://show/")?;
    (!key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then_some(key)
}

fn refresh(s: &mut Clock) {
    let Some(handle) = s.handle.clone() else {
        return;
    };
    s.list_request = s.list_request.wrapping_add(1);
    let request = s.list_request;
    let h = handle.clone();
    alarms::list(move |result| {
        h.update(move |s, tx| {
            if request != s.list_request {
                return;
            }
            tx.instant();
            s.entries = match result {
                Ok(entries) => entries,
                Err(error) => {
                    s.status = format!("Could not load alarms: {error}");
                    return;
                }
            };
            let ringing = s.entries.iter().any(|entry| entry.occurrence.is_some());
            if ringing || s.show_key.is_some() {
                alarms::stop_preview(|_| {});
                s.page = Page::List;
                tx.scroll_to_instant("alarm-scroll", 0.0, 0.0);
            }
            if let Some(key) = s.show_key.take() {
                s.next.clear();
                s.status.clear();
                if ringing {
                    return;
                }
                if let Some(index) = s.entries.iter().position(|e| e.key == key) {
                    if s.entries[index].id.starts_with("timer-") {
                        s.entries[..=index].rotate_right(1);
                        s.status =
                            "One-minute alarm selected. To change it, schedule another.".into();
                    } else {
                        s.page = Page::Editor(Draft::from_entry(&s.entries[index]));
                    }
                } else {
                    s.status = "Alarm no longer available.".into();
                }
            }
        })
    });
    let h = handle.clone();
    alarms::exact_access(move |result| h.update(move |s, _| s.exact = access(result)));
    let h = handle.clone();
    alarms::full_screen_access(move |result| h.update(move |s, _| s.fullscreen = access(result)));
    hobel_notify::permission(move |permission| {
        handle.update(move |s, _| {
            s.notifications = format!("{permission:?}");
        })
    });
}

fn access<E: std::fmt::Display>(result: Result<bool, E>) -> String {
    match result {
        Ok(true) => "Allowed".into(),
        Ok(false) => "Not allowed".into(),
        Err(error) => format!("Unavailable: {error}"),
    }
}

fn complete<T: Send + 'static>(
    handle: AppHandle<Clock>,
    message: &'static str,
    result: Result<T, impl std::fmt::Display>,
) {
    let status = result_message(message, result);
    handle.update(move |s, _| {
        s.operation = Operation::Idle;
        s.status = status;
        refresh(s);
    });
}

fn result_message<T>(message: &str, result: Result<T, impl std::fmt::Display>) -> String {
    match result {
        Ok(_) => message.to_owned(),
        Err(error) => format!("Not changed: {error}"),
    }
}

fn save(s: &mut Clock) {
    if !matches!(s.operation, Operation::Idle) {
        return;
    }
    let Page::Editor(draft) = &s.page else { return };
    let alarm = match draft.alarm() {
        Ok(alarm) => alarm,
        Err(error) => {
            s.status = error.into();
            return;
        }
    };
    let Some(handle) = s.handle.clone() else {
        return;
    };
    s.operation = Operation::Pending;
    s.status = "Saving…".into();
    alarms::arm(alarm, move |result| {
        let ok = result.is_ok();
        let h = handle.clone();
        if ok {
            h.update(|s, _| {
                s.page = Page::List;
                alarms::stop_preview(|_| {});
            });
        }
        complete(handle, "Alarm saved.", result);
    });
}

fn one_minute(s: &mut Clock) {
    if !matches!(s.operation, Operation::Idle) {
        return;
    }
    let Some(handle) = s.handle.clone() else {
        return;
    };
    s.operation = Operation::Pending;
    s.status = "Scheduling…".into();
    let alarm = AlarmClock::new(
        format!("timer-{}", new_id()),
        When::after(Duration::from_secs(60)),
        "One-minute alarm",
    );
    alarms::arm(alarm, move |result| {
        complete(handle, "One-minute alarm scheduled.", result)
    });
}

fn unit_action(s: &mut Clock, action: impl FnOnce(AppHandle<Clock>)) {
    if !matches!(s.operation, Operation::Idle) {
        return;
    }
    if let Some(handle) = s.handle.clone() {
        s.operation = Operation::Pending;
        s.status = "Working…".into();
        action(handle);
    }
}

fn editor(s: &mut Clock) -> &mut Draft {
    match &mut s.page {
        Page::Editor(draft) => draft,
        Page::List => unreachable!(),
    }
}

/// Starts the native clock app.
pub fn start() {
    app().run();
}

hobel::android_main!(start);

#[cfg(test)]
mod tests;
