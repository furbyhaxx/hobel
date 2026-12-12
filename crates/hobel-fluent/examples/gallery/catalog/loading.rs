//! A timed sample report with a stable result region and measurable notebook progress.

use hobel::machine::{Attempt, Effects, Seq};
use hobel::{Cx, El, LiveRegion, MotionIntent, Tx, col, el, row};
use hobel_fluent::{Button, FluentTheme, FluentTransition, Icon, ProgressRing, Skeleton, Spinner, Text, TextRole};
use hobel_icons as glyphs;

use super::{State, card};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Notebook,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Idle,
    Finding {
        attempt: Attempt,
        due: f64,
        source: Source,
    },
    Reading {
        attempt: Attempt,
        due: f64,
        done: usize,
        total: usize,
    },
    Ready {
        total: usize,
    },
    Failed,
}

enum Event {
    Start {
        attempt: Attempt,
        now: f64,
        source: Source,
    },
    Timer {
        attempt: Attempt,
        now: f64,
        notes: usize,
    },
    Leave,
}

enum Effect {
    WakeAt(f64),
    Announce(&'static str, LiveRegion),
}

impl Phase {
    fn pending(self) -> Option<(Attempt, f64)> {
        match self {
            Self::Finding { attempt, due, .. } | Self::Reading { attempt, due, .. } => {
                Some((attempt, due))
            }
            _ => None,
        }
    }

    fn step(&mut self, event: Event) -> Effects<Effect> {
        match (*self, event) {
            (
                _,
                Event::Start {
                    attempt,
                    now,
                    source,
                },
            ) => {
                let due = now + 1.0;
                *self = Self::Finding {
                    attempt,
                    due,
                    source,
                };
                Effects::two(
                    Effect::WakeAt(due),
                    Effect::Announce("Finding notes for the route summary", LiveRegion::Polite),
                )
            }
            (
                Self::Finding {
                    attempt,
                    due,
                    source,
                },
                Event::Timer {
                    attempt: answered,
                    now,
                    notes,
                },
            ) if attempt == answered && now >= due => {
                if source == Source::Unavailable {
                    *self = Self::Failed;
                    Effects::one(Effect::Announce(
                        "Notebook unavailable. You can try the local notebook.",
                        LiveRegion::Assertive,
                    ))
                } else if notes == 0 {
                    *self = Self::Ready { total: 0 };
                    Effects::one(Effect::Announce("Route summary ready", LiveRegion::Polite))
                } else {
                    let due = now + 0.46;
                    *self = Self::Reading {
                        attempt,
                        due,
                        done: 0,
                        total: notes,
                    };
                    Effects::one(Effect::WakeAt(due))
                }
            }
            (
                Self::Reading {
                    attempt,
                    due,
                    done,
                    total,
                },
                Event::Timer {
                    attempt: answered,
                    now,
                    ..
                },
            ) if attempt == answered && now >= due => {
                let done = (done + total.div_ceil(4)).min(total);
                if done >= total {
                    *self = Self::Ready { total };
                    Effects::one(Effect::Announce("Route summary ready", LiveRegion::Polite))
                } else {
                    let due = now + 0.46;
                    *self = Self::Reading {
                        attempt,
                        due,
                        done,
                        total,
                    };
                    Effects::one(Effect::WakeAt(due))
                }
            }
            (Self::Finding { .. } | Self::Reading { .. }, Event::Leave) => {
                *self = Self::Idle;
                Effects::none()
            }
            _ => Effects::none(),
        }
    }
}

#[derive(Default)]
pub(super) struct Showcase {
    phase: Phase,
    sequence: Seq,
    pub(super) promote: bool,
}

impl Showcase {
    fn start(&mut self, source: Source, tx: &mut Tx) {
        let attempt = self.sequence.next();
        self.dispatch(
            Event::Start {
                attempt,
                now: tx.clock(),
                source,
            },
            tx,
        );
    }

    pub(super) fn dismiss(&mut self) {
        self.phase.step(Event::Leave);
    }

    fn dispatch(&mut self, event: Event, tx: &mut Tx) -> bool {
        let prior = self.phase;
        for effect in self.phase.step(event) {
            match effect {
                Effect::WakeAt(due) => tx.wake_at(due),
                Effect::Announce(message, region) => tx.announce(message, region),
            }
        }
        if prior.pending().is_some() && self.phase.pending().is_none() {
            // Timer commits need explicit animation for the result and progress indicator fades.
            tx.animated();
        }
        self.phase != prior
    }
}

pub(super) fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let demo = &mut s.catalog.loading;
    let Some((attempt, due)) = demo.phase.pending() else {
        return false;
    };
    if now < due {
        return false;
    }
    let notes = s.notes.iter().filter(|note| !note.archived).count();
    demo.dispatch(
        Event::Timer {
            attempt,
            now,
            notes,
        },
        tx,
    )
}

pub(super) fn view(s: &State, cx: &Cx<State>, theme: &FluentTheme) -> El {
    let phase = s.catalog.loading.phase;
    let kit = theme.kit(cx.system_dark());
    let progress = match phase {
        Phase::Finding { .. } => Some(Spinner::new("Route summary progress").build(&kit)),
        Phase::Reading { done, total, .. } => Some(ProgressRing::build(
            "Route summary progress",
            Some(done as f32 / total as f32),
            24.0,
            &kit,
        )),
        _ => None,
    };
    let status = match phase {
        Phase::Idle => "Prepare a summary of the current notebook.".to_owned(),
        Phase::Finding { .. } => "Finding notes …".to_owned(),
        Phase::Reading { done, total, .. } => format!("Reading notes … {done} of {total}"),
        Phase::Ready { .. } => "Route summary ready".to_owned(),
        Phase::Failed => "Notebook unavailable".to_owned(),
    };
    let strip = row()
        .key("summary-status")
        .min_h(48.0)
        .items_center()
        .gap(10.0)
        .child(
            el().size(24.0, 24.0)
                .center()
                .children(progress.map(|indicator| {
                    let indicator = if theme.immediate_presence() {
                        indicator.instant_entrances()
                    } else {
                        indicator
                    };
                    indicator
                        .key("summary-progress")
                        .transition(theme.transition(FluentTransition::Disclosure))
                })),
        )
        .child(
            Text::new(status, TextRole::Body)
                .build(theme)
                .min_w(0.0)
                .grow(1.0)
                .motion_intent(MotionIntent::CUT),
        );
    let (body_key, body) = match phase {
        Phase::Finding { .. } | Phase::Reading { .. } => {
            ("summary-placeholders", placeholders(theme, cx))
        }
        Phase::Ready { total } => ("summary-complete", report(total, theme)),
        Phase::Failed => (
            "summary-unavailable",
            outcome(
                &glyphs::ALERT_TRIANGLE,
                "Try the local notebook",
                "The unavailable notebook returned no notes.",
                theme,
            ),
        ),
        Phase::Idle => (
            "summary-empty",
            outcome(
                &glyphs::BOOK_OPEN,
                "Route summary",
                "Active notes in the current notebook",
                theme,
            ),
        ),
    };
    let result = col()
        .key("summary-result")
        .w_full()
        .h(154.0)
        .radius(6.0)
        .outline(1.0, -1.0, kit.c.border_base)
        .role("region")
        .label("Route summary result")
        .busy(phase.pending().is_some())
        .child(
            el().key(body_key)
                .pin(Some(12.0), Some(12.0), Some(12.0), Some(12.0))
                .transition(theme.transition(FluentTransition::Disclosure))
                .child(body.instant_entrances()),
        );
    card("Route summary", theme)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .child(Button::new("route-summary-start", "Prepare summary").build(
                    theme,
                    |s: &mut State, tx| {
                        s.catalog.loading.start(Source::Notebook, tx);
                    },
                ))
                .child(
                    Button::new("route-summary-unavailable", "Try unavailable notebook").build(
                        theme,
                        |s: &mut State, tx| {
                            s.catalog.loading.start(Source::Unavailable, tx);
                        },
                    ),
                ),
        )
        .child(strip)
        .child(result)
}

fn placeholders(theme: &FluentTheme, cx: &Cx<State>) -> El {
    col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .h(44.0)
                .items_center()
                .gap(12.0)
                .child(
                    Skeleton::circle(40.0)
                        .pulse()
                        .build(theme, cx)
                        .key("summary-placeholder-circle"),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(6.0)
                        .child(Skeleton::line(0.58, 13.0).pulse().build(theme, cx))
                        .child(Skeleton::line(0.38, 10.0).pulse().build(theme, cx)),
                ),
        )
        .child(
            Skeleton::rectangle(66.0)
                .pulse()
                .build(theme, cx)
                .key("summary-placeholder-block"),
        )
}

fn report(total: usize, theme: &FluentTheme) -> El {
    outcome(
        &glyphs::CHECK,
        "Local notebook",
        &format!(
            "{total} active {} in this summary",
            if total == 1 { "note" } else { "notes" }
        ),
        theme,
    )
    .child(
        el().w_full()
            .h(66.0)
            .padding(10.0)
            .radius(6.0)
            .fill(theme.canvas())
            .child(Text::new("Current outing records", TextRole::Body).build(theme)),
    )
}

fn outcome(glyph: &'static hobel::Icon, title: &str, detail: &str, theme: &FluentTheme) -> El {
    col().w_full().gap(12.0).child(
        row()
            .h(44.0)
            .items_center()
            .gap(12.0)
            .child(
                el().size(40.0, 40.0)
                    .center()
                    .radius(20.0)
                    .fill(theme.canvas())
                    .child(Icon::new(glyph, 18.0).build(theme)),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(Text::new(title, TextRole::BodyStrong).build(theme))
                    .child(
                        Text::new(detail, TextRole::Caption)
                            .secondary(true)
                            .build(theme),
                    ),
            ),
    )
}
