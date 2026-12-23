use hobel::alarms;
use hobel::{Cx, El, ScrollSpec, col, row, text};
use hobel_kit::{Button, ButtonVariant, Kit, Switch, TextInput, root};

use crate::model::{Draft, Sound};
use crate::{Clock, Page, editor, one_minute, refresh, save, unit_action};

pub(crate) fn view(s: &Clock, cx: &mut Cx<Clock>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    let [top, right, bottom, left] = cx.safe_area();
    let content = match &s.page {
        Page::List => list(s, &k).key("alarms"),
        Page::Editor(draft) => edit(s, draft, &k).key("editor"),
    };
    root(
        col()
            .w_full()
            .h_full()
            .fill(k.c.page)
            .pt(top)
            .pr(right)
            .pb(bottom + cx.keyboard_inset())
            .pl(left)
            .child(
                col()
                    .key("alarm-scroll")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(content),
            ),
        Vec::new(),
    )
}

fn copy(value: impl Into<String>, k: &Kit) -> El {
    text(value.into())
        .font(k.ty.ui)
        .color(k.c.text_muted)
        .wrap()
        .w_full()
}

fn title(value: impl Into<String>, k: &Kit) -> El {
    text(value.into())
        .font(k.ty.body_medium)
        .color(k.c.text_base)
        .wrap()
        .w_full()
}

fn card(content: El, k: &Kit) -> El {
    col()
        .w_full()
        .padding(16.0)
        .gap(10.0)
        .radius(14.0)
        .fill(k.c.layer_01)
        .child(content)
}

fn list(s: &Clock, k: &Kit) -> El {
    let mut body = col()
        .w_full()
        .padding(20.0)
        .gap(14.0)
        .child(copy("HOBEL  /  CLOCK", k))
        .child(title("Your alarms", k));
    if !s.status.is_empty() {
        body = body.child(card(copy(&s.status, k), k));
    }

    for entry in s.entries.iter().filter(|e| e.occurrence.is_some()) {
        let token = entry.occurrence.clone().unwrap_or_default();
        let snooze = token.clone();
        body = body.child(card(
            col()
                .w_full()
                .gap(10.0)
                .child(title(format!("Ringing · {}", entry.label), k))
                .child(copy("Your alarm is active.", k))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            Button::new("Snooze")
                                .on_press(move |s: &mut Clock| {
                                    let token = snooze.clone();
                                    unit_action(s, move |h| {
                                        alarms::snooze(&token, move |r| {
                                            crate::complete(h, "Snoozed.", r)
                                        })
                                    });
                                })
                                .build(k)
                                .grow(1.0)
                                .min_h(48.0),
                        )
                        .child(
                            Button::new("Dismiss")
                                .variant(ButtonVariant::Outline)
                                .on_press(move |s: &mut Clock| {
                                    let token = token.clone();
                                    unit_action(s, move |h| {
                                        alarms::dismiss(&token, move |r| {
                                            crate::complete(h, "Dismissed.", r)
                                        })
                                    });
                                })
                                .build(k)
                                .grow(1.0)
                                .min_h(48.0),
                        ),
                ),
            k,
        ));
    }
    body = body
        .child(
            Button::new("+ Add alarm")
                .on_press_tx(|s: &mut Clock, tx| {
                    tx.instant();
                    tx.scroll_to_instant("alarm-scroll", 0.0, 0.0);
                    s.page = Page::Editor(Draft::new(crate::new_id()));
                    s.status.clear();
                    s.next.clear();
                })
                .build(k)
                .w_full()
                .min_h(48.0),
        )
        .child(
            Button::new("Ring in one minute")
                .variant(ButtonVariant::Outline)
                .on_press(one_minute)
                .build(k)
                .w_full()
                .min_h(48.0),
        );
    if s.entries.is_empty() {
        body = body.child(card(
            copy("No alarms yet. Add one, or try a one-minute alarm.", k),
            k,
        ));
    }
    for entry in &s.entries {
        let id = entry.id.clone();
        let edit_id = id.clone();
        let toggle_id = id.clone();
        let enabled = entry.enabled;
        let mut details = col()
            .w_full()
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(
                        title(
                            if entry.label.is_empty() {
                                "Alarm".to_owned()
                            } else {
                                entry.label.clone()
                            },
                            k,
                        )
                        .grow(1.0),
                    )
                    .child(
                        Switch::new(enabled)
                            .label(format!("Enable {}", entry.label))
                            .hide_label()
                            .on_toggle(move |s: &mut Clock| {
                                let id = toggle_id.clone();
                                unit_action(s, move |h| {
                                    alarms::set_enabled(&id, !enabled, move |r| {
                                        crate::complete(h, "Alarm updated.", r)
                                    })
                                });
                            })
                            .build(k)
                            .min_h(48.0),
                    ),
            )
            .child(copy(
                if entry.next.is_empty() {
                    entry.state.clone()
                } else {
                    format!("{} · {}", entry.next, entry.state)
                },
                k,
            ));
        if !entry.outcome.is_empty() && entry.outcome != entry.state {
            details = details.child(copy(format!("Last outcome: {}", entry.outcome), k));
        }
        if !entry.warning.is_empty() {
            details = details.child(copy(format!("Attention: {}", entry.warning), k));
        }
        details = details.child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    Button::new("Edit")
                        .variant(ButtonVariant::Outline)
                        .on_press_tx(move |s: &mut Clock, tx| {
                            if let Some(e) = s.entries.iter().find(|e| e.id == edit_id) {
                                tx.instant();
                                tx.scroll_to_instant("alarm-scroll", 0.0, 0.0);
                                if e.id.starts_with("timer-") {
                                    s.status = "One-minute alarms cannot be edited. Delete this alarm and schedule another.".into();
                                } else {
                                    s.page = Page::Editor(Draft::from_entry(e));
                                    s.status.clear();
                                    s.next.clear();
                                }
                            }
                        })
                        .build(k)
                        .grow(1.0)
                        .min_h(48.0),
                )
                .child(
                    Button::new("Delete")
                        .variant(ButtonVariant::Ghost)
                        .on_press(move |s: &mut Clock| {
                            let id = id.clone();
                            unit_action(s, move |h| {
                                alarms::cancel(&id, move |r| {
                                    crate::complete(h, "Alarm deleted.", r)
                                })
                            });
                        })
                        .build(k)
                        .grow(1.0)
                        .min_h(48.0),
                ),
        );
        body = body.child(card(details, k));
    }
    body = body.child(card(col().w_full().gap(10.0)
        .child(title("Alarm access", k))
        .child(copy(format!("Exact alarms: {}", s.exact), k))
        .child(copy(format!("Notifications: {}", s.notifications), k))
        .child(copy(format!("Full-screen presentation: {}", s.fullscreen), k))
        .child(copy("Exact alarms and notifications are needed for reliable controls. Full-screen access only changes presentation; the alarm can still ring without it.", k))
        .child(Button::new("Exact alarm settings").variant(ButtonVariant::Outline).on_press(|s: &mut Clock| {
            if let Some(h) = s.handle.clone() { alarms::open_exact_settings(move |result| {
                if let Err(error) = result { h.update(move |s, _| s.status = format!("Could not open exact alarm settings: {error}")); }
            }); }
        }).build(k).w_full().min_h(48.0))
        .child(Button::new("Allow notifications").variant(ButtonVariant::Outline).on_press(|s: &mut Clock| {
            if let Some(h) = s.handle.clone() { hobel_notify::request_permission(move |p| h.update(move |s, _| s.notifications = format!("{p:?}"))); }
        }).build(k).w_full().min_h(48.0))
        .child(Button::new("Full-screen settings").variant(ButtonVariant::Outline).on_press(|s: &mut Clock| {
            if let Some(h) = s.handle.clone() { alarms::open_full_screen_settings(move |result| {
                if let Err(error) = result { h.update(move |s, _| s.status = format!("Could not open full-screen settings: {error}")); }
            }); }
        }).build(k).w_full().min_h(48.0))
        .child(Button::new("Refresh access and alarms").variant(ButtonVariant::Ghost).on_press(refresh).build(k).w_full().min_h(48.0)), k));
    body
}

fn edit(s: &Clock, d: &Draft, k: &Kit) -> El {
    let mut body = col()
        .w_full()
        .padding(20.0)
        .gap(14.0)
        .child(copy("HOBEL  /  EDIT ALARM", k))
        .child(title("Label", k))
        .child(
            TextInput::new(&d.label)
                .label("Label")
                .on_edit(|s: &mut Clock| &mut editor(s).label)
                .build(k)
                .w_full(),
        )
        .child(title("Time · hour (0–23) and minute (0–59)", k))
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(
                    TextInput::new(&d.hour)
                        .label("Hour (0–23)")
                        .on_edit(|s: &mut Clock| {
                            s.next.clear();
                            &mut editor(s).hour
                        })
                        .build(k)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    TextInput::new(&d.minute)
                        .label("Minute (0–59)")
                        .on_edit(|s: &mut Clock| {
                            s.next.clear();
                            &mut editor(s).minute
                        })
                        .build(k)
                        .grow(1.0)
                        .min_w(0.0),
                ),
        )
        .child(copy(
            "Repeat · choose days, or leave empty for the next occurrence",
            k,
        ));
    let mut days = row().w_full().gap(4.0);
    for (i, day) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
        let full = [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ][i];
        let selected = d.days & (1 << i) != 0;
        days = days.child(
            Button::new(*day)
                .variant(if selected {
                    ButtonVariant::Contrast
                } else {
                    ButtonVariant::Outline
                })
                .on_press(move |s: &mut Clock| {
                    editor(s).days ^= 1 << i;
                    s.next.clear();
                })
                .build(k)
                .key(full)
                .px(0.0)
                .label(format!(
                    "{full}: {}",
                    if selected { "selected" } else { "not selected" }
                ))
                .grow(1.0)
                .min_w(0.0)
                .min_h(48.0),
        );
    }
    body = body.child(days).child(
        Button::new("Check next occurrence")
            .variant(ButtonVariant::Outline)
            .on_press(|s: &mut Clock| {
                let Page::Editor(d) = &s.page else { return };
                let when = match d.when() {
                    Ok(w) => w,
                    Err(e) => {
                        s.next = e.into();
                        return;
                    }
                };
                let signature = (d.hour.text.clone(), d.minute.text.clone(), d.days);
                if let Some(h) = s.handle.clone() {
                    alarms::next(when, move |result| {
                        h.update(move |s, _| {
                            if let Page::Editor(d) = &s.page {
                                if (d.hour.text.clone(), d.minute.text.clone(), d.days) == signature
                                {
                                    s.next = match result {
                                        Ok(next) => next,
                                        Err(e) => format!("Unable to calculate: {e}"),
                                    };
                                }
                            }
                        })
                    });
                }
            })
            .build(k)
            .w_full()
            .min_h(48.0),
    );
    if !s.next.is_empty() {
        body = body.child(copy(format!("Next: {}", s.next), k));
    }
    body = body.child(title("Sound & vibration", k));
    for (sound, label) in [
        (Sound::System, "System alarm"),
        (Sound::Bell, "Hobel bell"),
        (Sound::Silent, "Silent"),
    ] {
        body = body.child(
            Button::new(format!(
                "{} {label}",
                if d.sound == sound { "●" } else { "○" }
            ))
            .variant(ButtonVariant::Outline)
            .on_press(move |s: &mut Clock| {
                editor(s).sound = sound;
                alarms::stop_preview(|_| {});
            })
            .build(k)
            .w_full()
            .min_h(48.0),
        );
    }
    body = body
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    Button::new("Preview sound")
                        .variant(ButtonVariant::Outline)
                        .on_press(|s: &mut Clock| {
                            let tone = editor(s).sound.tone();
                            if let Some(h) = s.handle.clone() {
                                alarms::preview(tone, move |r| {
                                    h.update(move |s, _| {
                                        s.status = match r {
                                            Ok(()) => "Preview requested.".into(),
                                            Err(e) => format!("Preview unavailable: {e}"),
                                        };
                                    })
                                });
                            }
                        })
                        .build(k)
                        .grow(1.0)
                        .min_h(48.0),
                )
                .child(
                    Button::new("Stop preview")
                        .variant(ButtonVariant::Ghost)
                        .on_press(|_: &mut Clock| alarms::stop_preview(|_| {}))
                        .build(k)
                        .grow(1.0)
                        .min_h(48.0),
                ),
        )
        .child(
            Switch::new(d.vibrate)
                .label("Vibrate")
                .on_toggle(|s: &mut Clock| {
                    let d = editor(s);
                    d.vibrate = !d.vibrate;
                })
                .build(k)
                .min_h(48.0),
        )
        .child(title("Snooze minutes (1–60)", k))
        .child(
            TextInput::new(&d.snooze)
                .label("Snooze minutes (1–60)")
                .on_edit(|s: &mut Clock| &mut editor(s).snooze)
                .build(k)
                .w_full(),
        )
        .child(title("Auto-silence after minutes (1–60)", k))
        .child(
            TextInput::new(&d.ring)
                .label("Auto-silence after minutes (1–60)")
                .on_edit(|s: &mut Clock| &mut editor(s).ring)
                .build(k)
                .w_full(),
        )
        .child(
            Button::new("Save alarm")
                .on_press(save)
                .build(k)
                .w_full()
                .min_h(48.0),
        )
        .child(
            Button::new("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut Clock| {
                    if matches!(s.operation, crate::Operation::Idle) {
                        alarms::stop_preview(|_| {});
                        s.page = Page::List;
                        s.status.clear();
                    }
                })
                .build(k)
                .w_full()
                .min_h(48.0),
        );
    if !s.status.is_empty() {
        body = body.child(copy(&s.status, k));
    }
    body
}
