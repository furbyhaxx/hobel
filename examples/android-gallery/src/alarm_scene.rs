//! Reminders and clock controls share the hub so cold next-alarm links work too.

use crate::hub::Hub;
use hobel::alarms::{self, Alarm, AlarmClock, Entry, Timing, When};
use hobel::{col, text, AppHandle, El};
use hobel_kit::{Button, Kit};
use std::time::Duration;

#[derive(Default)]
pub(crate) struct Panel {
    rings: Option<alarms::Subscription>,
    handle: Option<AppHandle<Hub>>,
    entries: Vec<Entry>,
    status: String,
    exact: String,
    expanded: bool,
    detail: Option<String>,
}

impl Panel {
    pub(crate) fn ready(&mut self, handle: AppHandle<Hub>) {
        let listener = handle.clone();
        self.rings = Some(alarms::subscribe(move || {
            listener.update(|s, _| s.alarms.refresh())
        }));
        self.handle = Some(handle);
        self.refresh();
    }

    pub(crate) fn show(&mut self, key: &str) {
        self.detail = Some(key.to_owned());
        self.expanded = true;
        self.refresh();
    }

    pub(crate) fn hide_details(&mut self) {
        self.detail = None;
        self.expanded = self.entries.iter().any(|e| e.occurrence.is_some());
    }

    pub(crate) fn refresh(&self) {
        let Some(handle) = self.handle.clone() else {
            return;
        };
        let h = handle.clone();
        alarms::exact_access(move |r| {
            h.update(move |s, _| {
                s.alarms.exact = match r {
                    Ok(true) => "Exact access granted".into(),
                    Ok(false) => "Exact access required for wake-ups".into(),
                    Err(e) => e.to_string(),
                };
            })
        });
        alarms::list(move |result| {
            handle.update(move |s, tx| match result {
                Ok(entries) => {
                    if entries.iter().any(|entry| entry.occurrence.is_some()) {
                        s.alarms.expanded = true;
                        tx.scroll_to_instant("hub-scroll", 0.0, 0.0);
                    }
                    s.alarms.entries = entries;
                }
                Err(e) => s.alarms.status = e.to_string(),
            })
        });
    }

    fn reply<T>(
        &self,
        success: &'static str,
    ) -> impl FnOnce(Result<T, alarms::Error>) + Send + 'static + use<T> {
        let handle = self.handle.clone();
        move |result| {
            let status = result.map_or_else(|e| e.to_string(), |_| success.to_string());
            if let Some(handle) = handle {
                handle.update(move |s, _| {
                    s.alarms.status = status;
                    s.alarms.refresh();
                });
            }
        }
    }

    pub(crate) fn view(&self, kit: &Kit) -> El {
        let button = |label: &str, action: Box<dyn Fn(&mut Panel)>| {
            Button::new(label.to_owned())
                .on_press(move |s: &mut Hub| action(&mut s.alarms))
                .build(kit)
                .min_h(48.0)
                .w_full()
        };
        let line = |s: String| {
            text(s)
                .color(kit.c.text_base)
                .font(kit.ty.ui)
                .wrap()
                .w_full()
        };
        let mut body = col().w_full().gap(8.0).child(button(
            "Alarms and reminders",
            Box::new(|p| {
                p.expanded = !p.expanded;
                p.detail = None;
                if p.expanded {
                    p.refresh();
                }
            }),
        ));
        if !self.expanded {
            return body;
        }
        for entry in self.entries.iter().filter(|e| e.occurrence.is_some()) {
            let token = entry.occurrence.clone().unwrap();
            let dismiss = token.clone();
            body = body
                .child(line(format!("Ringing: {}", entry.label)))
                .child(button(
                    "Snooze",
                    Box::new(move |p| alarms::snooze(&token, p.reply("Snoozed"))),
                ))
                .child(button(
                    "Dismiss",
                    Box::new(move |p| alarms::dismiss(&dismiss, p.reply("Dismissed"))),
                ));
        }
        if let Some(key) = &self.detail {
            let selected = self.entries.iter().find(|entry| &entry.key == key);
            body = body.child(line(selected.map_or_else(
                || "Alarm unavailable".into(),
                |e| format!("Next alarm: {} · {}", e.label, e.next),
            )));
        }
        body = body
            .child(line(self.status.clone()))
            .child(line(format!("{} · Notification controls only", self.exact)))
            .child(button(
                "Allow notifications",
                Box::new(|p| {
                    let handle = p.handle.clone();
                    hobel_notify::request_permission(move |result| {
                        if let Some(h) = handle {
                            h.update(move |s, _| {
                                s.alarms.status = format!("Notifications: {result:?}")
                            });
                        }
                    });
                }),
            ))
            .child(button(
                "Alarms & reminders settings",
                Box::new(|p| alarms::open_exact_settings(p.reply("Check access on return"))),
            ))
            .child(button(
                "Ring in one minute",
                Box::new(|p| {
                    alarms::arm(
                        AlarmClock::new(
                            "wake",
                            When::after(Duration::from_secs(60)),
                            "Gallery alarm",
                        ),
                        p.reply("Wake-up armed"),
                    )
                }),
            ))
            .child(line(
                "Reminders · replace Review notes in one minute".into(),
            ));
        for timing in [
            Timing::Flexible,
            Timing::WhileIdle,
            Timing::Exact,
            Timing::ExactWhileIdle,
        ] {
            body = body.child(button(
                &format!("{timing:?}"),
                Box::new(move |p| {
                    alarms::schedule(
                        Alarm::new(
                            "review",
                            When::after(Duration::from_secs(60)),
                            "Review notes",
                        )
                        .body("Tap to open the notifications demo")
                        .timing(timing)
                        .sound(true),
                        p.reply("Reminder scheduled"),
                    )
                }),
            ));
        }
        for entry in &self.entries {
            let id = entry.id.clone();
            body = body
                .child(line(format!(
                    "{} · {} {} {} {}",
                    entry.label, entry.state, entry.next, entry.outcome, entry.warning
                )))
                .child(button(
                    &format!("Cancel {}", entry.label),
                    Box::new(move |p| alarms::cancel(&id, p.reply("Canceled"))),
                ));
        }
        body.child(button("Refresh alarms", Box::new(|p| p.refresh())))
    }
}
