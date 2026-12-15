use std::cell::Cell;
use std::rc::Rc;

use hobel::machine::Effects;
use hobel::{Drag, El, Live, Phase, ScrollPos, ScrollSource, ScrollSpec, Transition, Tx, col, el, icon, row};

use crate::{Kit, Spinner};

const BADGE: f32 = 40.0;
const REST: f32 = BADGE + 12.0;

/// The phase of a pull-to-refresh gesture or request.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PullToRefreshPhase {
    /// Nothing is being pulled or refreshed.
    #[default]
    Idle,
    /// The user is pulling below the top edge.
    Pulling {
        /// Progress towards the threshold; `1.0` is enough to refresh.
        progress: f32,
    },
    /// A refresh is active.
    Refreshing,
    /// The indicator is returning to its hidden position.
    Settling,
}

/// Input to the pull-to-refresh state machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PullToRefreshEvent {
    /// Pull distance in points below the scroll viewport's top edge.
    Pull(f32),
    /// The finger lifted.
    Release,
    /// A gesture was cancelled or the user moved back inside the scrolling range.
    Cancel,
    /// An explicit refresh, for example from a keyboard-accessible button.
    Refresh,
    /// The active refresh finished (succeeded or failed).
    Complete,
    /// The indicator reached its hidden position.
    Settled,
}

/// What the refresh transition asks the component to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PullToRefreshEffect {
    /// Follow the pull at this offset.
    Track(f32),
    /// Spring to this offset.
    Settle(f32),
    /// Start the app's refresh request.
    Refresh,
}

#[derive(Debug)]
struct Observation {
    sample: Cell<Observed>,
    release: Live<[f32; 2]>,
}

/// The app owns this state and calls [`Self::complete`] when its refresh request finishes.
#[derive(Debug)]
pub struct PullToRefreshState {
    phase: PullToRefreshPhase,
    offset: Live<[f32; 2]>,
    threshold: f32,
    observed: Rc<Observation>,
}

impl Default for PullToRefreshState {
    fn default() -> Self {
        Self::new(56.0)
    }
}

impl PullToRefreshState {
    /// Creates an idle state with the given overscroll threshold (default: 56 pt).
    pub fn new(threshold: f32) -> Self {
        let threshold = if threshold.is_finite() && threshold > 0.0 { threshold } else { 56.0 };
        Self {
            phase: PullToRefreshPhase::Idle,
            offset: Live::new([0.0, 0.0]),
            threshold,
            observed: Rc::new(Observation { sample: Cell::new(Observed::Rest), release: Live::new([0.0, 0.0]) }),
        }
    }

    /// Returns the current phase.
    pub fn phase(&self) -> PullToRefreshPhase {
        match (self.phase, self.observed.sample.get()) {
            (PullToRefreshPhase::Refreshing, _) => self.phase,
            (_, Observed::Pull(points)) => PullToRefreshPhase::Pulling { progress: points / self.threshold },
            _ => self.phase,
        }
    }

    /// Applies an event and updates the live indicator.
    pub fn step(&mut self, event: PullToRefreshEvent) -> Effects<PullToRefreshEffect> {
        if matches!(event, PullToRefreshEvent::Refresh | PullToRefreshEvent::Complete) {
            self.observed.sample.set(Observed::Rest);
        }
        let effects = step(&mut self.phase, event, self.threshold);
        for effect in effects.clone() {
            match effect {
                PullToRefreshEffect::Track(y) => {
                    self.offset.snap([0.0, y]);
                }
                PullToRefreshEffect::Settle(y) => {
                    self.offset.set([0.0, y]);
                }
                PullToRefreshEffect::Refresh => {}
            }
        }
        effects
    }

    /// Finishes the refresh and springs the indicator away.
    pub fn complete(&mut self) {
        self.step(PullToRefreshEvent::Complete);
    }
}

fn step(phase: &mut PullToRefreshPhase, event: PullToRefreshEvent, threshold: f32) -> Effects<PullToRefreshEffect> {
    use PullToRefreshEvent as E;
    use PullToRefreshPhase as P;
    match (*phase, event) {
        (P::Idle | P::Pulling { .. } | P::Settling, E::Pull(points)) if points.is_finite() && points > 0.0 => {
            let progress = points / threshold;
            *phase = P::Pulling { progress };
            Effects::one(PullToRefreshEffect::Track(indicator_offset(progress)))
        }
        (P::Pulling { progress: 1.0.. }, E::Release) | (P::Idle | P::Pulling { .. } | P::Settling, E::Refresh) => {
            *phase = P::Refreshing;
            Effects::two(PullToRefreshEffect::Settle(REST), PullToRefreshEffect::Refresh)
        }
        (P::Pulling { .. }, E::Cancel | E::Release) | (P::Refreshing, E::Complete) => {
            *phase = P::Settling;
            Effects::one(PullToRefreshEffect::Settle(0.0))
        }
        (P::Settling, E::Settled) => {
            *phase = P::Idle;
            Effects::none()
        }
        _ => Effects::none(),
    }
}

fn indicator_offset(progress: f32) -> f32 {
    (progress * REST).min(REST * 1.5)
}

#[derive(Clone, Copy, Debug)]
enum Observed {
    Rest,
    Pull(f32),
    Released { points: f32, cancelled: bool },
}

impl Observed {
    fn scroll(self, pos: ScrollPos) -> Self {
        match (self, pos.source, -pos.offset[1]) {
            (_, ScrollSource::Direct, y) if y > 0.0 => Self::Pull(y),
            (Self::Pull(points), ScrollSource::EdgeReturn, _) => Self::Released { points, cancelled: false },
            (Self::Pull(points), _, y) if y <= 0.0 => Self::Released { points, cancelled: true },
            (current, _, _) => current,
        }
    }
}

type Access<S> = dyn for<'a> Fn(&'a mut S) -> &'a mut PullToRefreshState;
type Refresh<S> = dyn Fn(&mut S, &mut Tx);

/// A scroll viewport with a pull-to-refresh indicator. Supply unscrolled list content, not a
/// separate scroll viewport. Give the container a bounded height (for example, a scaffold body).
/// Offer a separate refresh button or shortcut if users need to refresh without touch or a screen reader.
pub struct PullToRefresh<'a, S> {
    key: String,
    state: &'a PullToRefreshState,
    access: Rc<Access<S>>,
    body: El,
    refresh: Option<(String, Rc<Refresh<S>>)>,
}

impl<'a, S: 'static> PullToRefresh<'a, S> {
    /// Creates the viewport and binds it to app state.
    pub fn new(
        key: impl Into<String>,
        state: &'a PullToRefreshState,
        access: impl for<'b> Fn(&'b mut S) -> &'b mut PullToRefreshState + 'static,
        body: El,
    ) -> Self {
        Self { key: key.into(), state, access: Rc::new(access), body, refresh: None }
    }

    /// Runs on release past the threshold. The label also names the accessible refresh action.
    pub fn on_refresh(self, label: impl Into<String>, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_refresh_tx(label, move |s, _| f(s))
    }

    /// Like [`Self::on_refresh`], with access to the transaction.
    pub fn on_refresh_tx(mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.refresh = Some((label.into(), Rc::new(f)));
        self
    }

    /// Builds the scroll viewport and refresh indicator.
    pub fn build(self, k: &Kit) -> El {
        let root = col().key(self.key).w_full().h_full().min_h(0.0).clip_soft(0.0);
        let viewport = col()
            .key("refresh-viewport")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(self.body.w_full());
        let Some((label, refresh)) = self.refresh else {
            return root.child(viewport);
        };
        let observed = self.state.observed.clone();
        let live = self.state.offset.clone();
        let threshold = self.state.threshold;
        let refreshing = self.state.phase == PullToRefreshPhase::Refreshing;
        // The refresh threshold measures negative logical offsets, not visual stretch.
        let viewport = viewport.scroll_overscroll(hobel::Overscroll::RubberBand).on_scroll_offset(move |pos| {
            if refreshing {
                return;
            }
            let previous = observed.sample.get();
            let next = previous.scroll(pos);
            observed.sample.set(next);
            match next {
                Observed::Pull(points) => {
                    live.snap([0.0, indicator_offset(points / threshold)]);
                }
                Observed::Released { .. } if matches!(previous, Observed::Pull(_)) => {
                    // A separate live marker bridges the scroll observer to one app-state
                    // notification, even if the indicator did not move or is springing.
                    observed.release.snap([2.0 - observed.release.get()[0], 0.0]);
                }
                _ => {}
            }
        });
        let get = self.access.clone();
        let action = refresh.clone();
        let invoke = move |s: &mut S, tx: &mut Tx| {
            if get(s).step(PullToRefreshEvent::Refresh).into_iter().any(|e| e == PullToRefreshEffect::Refresh) {
                action(s, tx);
            } else {
                tx.live_only();
            }
        };
        let get = self.access.clone();
        let action = refresh.clone();
        let release = el()
            .absolute(0.0, 0.0)
            .size(1.0, 1.0)
            .a11y_hidden()
            .transition(Transition::none())
            .live_offset(&self.state.observed.release)
            .on_drawn_layout_tx(move |s, _, tx| {
                let state = get(s);
                if let Observed::Released { points, cancelled } = state.observed.sample.get() {
                    state.observed.sample.set(Observed::Rest);
                    state.step(PullToRefreshEvent::Pull(points));
                    let event = if cancelled { PullToRefreshEvent::Cancel } else { PullToRefreshEvent::Release };
                    if state.step(event).into_iter().any(|e| e == PullToRefreshEffect::Refresh) {
                        action(s, tx);
                        return;
                    }
                }
                tx.live_only();
            });
        let get = self.access.clone();
        let indicator = row()
            .key("refresh-indicator")
            .size(BADGE, BADGE)
            .center()
            .radius(BADGE / 2.0)
            .fill(k.c.layer_01)
            .transition(Transition::none())
            .live_offset(self.state.offset.smooth(k.motion.control))
            .on_drawn_layout_tx(move |s, _, tx| {
                let state = get(s);
                if state.offset.get()[1] == 0.0 {
                    state.step(PullToRefreshEvent::Settled);
                }
                tx.live_only();
            })
            .child(if refreshing {
                Spinner::new().build(k)
            } else {
                icon(k.glyph.chevron_down, 20.0).color(k.c.icon_accent)
            });

        // A non-overflowing viewport cannot rubber-band, so its surface claims the pull directly.
        let get = self.access;
        let viewport = viewport.label(label.clone()).focusable(true);
        let root = root
            .role("group")
            .label(label.clone())
            .a11y_action("refresh", label, invoke)
            .claims_drag_axis(false)
            .touch_drag_axis(false)
            .on_drag(move |s, d: &mut Drag, tx| {
                let state = get(s);
                let event = match d.phase {
                    Phase::Move if d.dy > 0.0 => PullToRefreshEvent::Pull(d.dy * 0.5),
                    Phase::Move => PullToRefreshEvent::Cancel,
                    Phase::Up if !d.cancelled() => PullToRefreshEvent::Release,
                    Phase::Up => PullToRefreshEvent::Cancel,
                    Phase::Down => {
                        tx.live_only();
                        return;
                    }
                };
                if state.step(event).into_iter().any(|e| e == PullToRefreshEffect::Refresh) {
                    refresh(s, tx);
                } else {
                    tx.live_only();
                }
            });
        root.child(viewport).child(release).child(
            row()
                .pin(Some(0.0), Some(-BADGE), Some(0.0), None)
                .h(BADGE)
                .center()
                .child(k.elevate(indicator, &k.elevation.raised)),
        )
    }
}

#[cfg(test)]
#[path = "refresh_tests.rs"]
mod tests;
