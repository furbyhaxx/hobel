use std::cell::RefCell;
use std::rc::Rc;

use hobel::{Cx, Direction, Drag, El, Key, KeyEvent, Live, Phase, col, machine::Effects};
use hobel_motion::{deceleration, project, rubber_band};

use super::Velocity;
use crate::{Kit, NavStack, TabNav};

/// The pager's motion, in logical page coordinates (increasing in reading order).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PagerPhase {
    /// At rest on the selected page.
    Idle,
    /// Following a horizontal gesture.
    Dragging {
        /// Page at the untransformed track origin.
        origin: usize,
        /// Fractional page when the finger went down.
        start: f32,
    },
    /// Springing to the selected page.
    Snapping {
        /// Page at the untransformed track origin.
        origin: usize,
    },
}

impl PagerPhase {
    fn origin(self, selected: usize) -> usize {
        match self {
            Self::Idle => selected,
            Self::Dragging { origin, .. } | Self::Snapping { origin } => origin,
        }
    }
}

enum PagerEvent {
    Start(f32),
    Move(f32),
    Release(f32),
    Cancel,
    GoTo(usize),
    Settled,
}

enum PagerEffect {
    Track { page: f32, x: f32 },
    Spring { page: usize, x: f32, velocity: f32 },
    Jump(usize),
}

#[derive(Clone, Copy)]
struct Geometry {
    width: f32,
    sign: f32,
    reduced: bool,
    offscreen: usize,
}

impl Geometry {
    fn track(self, origin: usize, page: f32) -> Effects<PagerEffect> {
        let x = if self.reduced { 0.0 } else { (origin as f32 - page) * self.width * self.sign };
        Effects::one(PagerEffect::Track { page, x })
    }

    fn bounds(self, selected: usize, last: usize) -> (usize, usize) {
        let window = self.offscreen.max(1);
        (selected.saturating_sub(window), selected.saturating_add(window).min(last))
    }
}

/// App-owned page selection and live motion. Indices start at zero.
pub struct PagerState {
    count: usize,
    selected: usize,
    phase: PagerPhase,
    position: Live<f32>,
    // Hobel binds translations as a physical x/y pair, not a scalar.
    offset: Live<[f32; 2]>,
}

impl PagerState {
    /// Starts on the first page. An empty pager renders no pages and ignores input.
    pub fn new(count: usize) -> Self {
        Self { count, selected: 0, phase: PagerPhase::Idle, position: Live::new(0.0), offset: Live::new([0.0; 2]) }
    }

    /// Selected page, or zero for an empty pager. Changes when the finger lifts.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Current motion phase.
    pub fn phase(&self) -> PagerPhase {
        self.phase
    }

    /// Fractional page while dragging, then the spring's destination.
    pub fn position(&self) -> f32 {
        self.position.get()
    }

    /// Jumps to the nearest valid page, interrupting any gesture or spring.
    pub fn go_to(&mut self, page: usize) -> bool {
        let before = self.selected;
        self.dispatch(PagerEvent::GoTo(page), None);
        before != self.selected
    }

    /// Updates the available range, clamping the selection when it shrinks.
    pub fn set_page_count(&mut self, count: usize) {
        if count != self.count {
            self.count = count;
            self.go_to(self.selected);
        }
    }

    fn dispatch(&mut self, event: PagerEvent, geometry: Option<Geometry>) {
        let effects = step(self, event, geometry);
        for effect in effects {
            match effect {
                PagerEffect::Jump(page) => {
                    self.selected = page;
                    self.position.snap(page as f32);
                    self.offset.snap([0.0; 2]);
                }
                PagerEffect::Track { page, x } => {
                    self.position.snap(page);
                    self.offset.snap([x, 0.0]);
                }
                PagerEffect::Spring { page, x, velocity } => {
                    self.selected = page;
                    self.position.snap(page as f32);
                    self.offset.set_with_velocity([x, 0.0], [velocity, 0.0]);
                }
            }
        }
    }
}

fn step(state: &mut PagerState, event: PagerEvent, geometry: Option<Geometry>) -> Effects<PagerEffect> {
    use PagerEvent as E;
    use PagerPhase as P;
    let last = state.count.saturating_sub(1);
    let selected = state.selected;
    let origin = state.phase.origin(selected);
    match (state.phase, event, geometry) {
        (_, E::GoTo(page), _) => {
            state.phase = P::Idle;
            Effects::one(PagerEffect::Jump(page.min(last)))
        }
        (P::Snapping { .. }, E::Settled, _) => {
            state.phase = P::Idle;
            Effects::one(PagerEffect::Jump(selected))
        }
        (_, E::Start(x), Some(g)) if last > 0 && g.width > 0.0 => {
            let start = origin as f32 - x * g.sign / g.width;
            state.phase = P::Dragging { origin, start };
            g.track(origin, start)
        }
        (P::Dragging { start, .. }, E::Move(dx), Some(g)) => {
            let raw = start - dx * g.sign / g.width;
            let (min, max) = g.bounds(selected, last);
            let bounded = raw.clamp(min as f32, max as f32);
            let page = bounded + rubber_band(raw - bounded, 1.0);
            g.track(origin, page)
        }
        (P::Dragging { .. }, event @ (E::Release(_) | E::Cancel), Some(g)) => {
            let (page, velocity) = match event {
                E::Release(v) => {
                    let velocity = -v * g.sign;
                    let projected = project(state.position(), velocity / g.width, deceleration::FAST);
                    let (min, max) = g.bounds(selected, last);
                    let page = (projected.round() as usize).clamp(min, max);
                    (page, v)
                }
                _ => (selected, 0.0),
            };
            if g.reduced || g.offscreen == 0 || (state.position() == page as f32 && velocity == 0.0) {
                state.phase = P::Idle;
                Effects::one(PagerEffect::Jump(page))
            } else {
                state.phase = P::Snapping { origin };
                let x = (origin as f32 - page as f32) * g.width * g.sign;
                Effects::one(PagerEffect::Spring { page, x, velocity })
            }
        }
        _ => Effects::none(),
    }
}

type Access<S> = dyn Fn(&mut S) -> &mut PagerState;
type Changed<S> = dyn Fn(&mut S, usize);

/// A clipped horizontal viewport. Only the selected page and its neighbours are built.
/// Give the pager a bounded parent and a unique key. Focus it for Left, Right, Home and End.
pub struct Pager<'a, S> {
    key: String,
    label: String,
    state: &'a PagerState,
    access: Rc<Access<S>>,
    changed: Option<Rc<Changed<S>>>,
    offscreen: usize,
}

impl<'a, S: 'static> Pager<'a, S> {
    /// Binds the viewport to an app-owned state and its mutable event accessor.
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        state: &'a PagerState,
        access: impl Fn(&mut S) -> &mut PagerState + 'static,
    ) -> Self {
        Self { key: key.into(), label: label.into(), state, access: Rc::new(access), changed: None, offscreen: 1 }
    }

    /// Number of neighbours mounted on each side. Zero switches pages without sliding.
    pub fn offscreen(mut self, count: usize) -> Self {
        self.offscreen = count;
        self
    }

    /// Builds pages in reading order. A page's key survives moves within the mounted window.
    pub fn build(self, k: &Kit, cx: &mut Cx<S>, mut render: impl FnMut(usize, &mut Cx<S>) -> El) -> El {
        let state = self.state;
        let selected = state.selected;
        let offscreen = self.offscreen;
        let reduced = cx.is_reduced_motion();
        let width = cx.layout_size(&self.key).map_or_else(|| cx.window_size().0, |size| size[0]);
        let mut panel = col().key(self.key.clone()).w_full().h_full().clip_soft(0.0).role("group").label(self.label);
        if state.count == 0 {
            return panel;
        }
        let panel_rect = Live::new([0.0; 4]);
        let track_rect = Live::new([0.0; 4]);
        panel = k
            .focus_ring(panel, 2.0, -2.0)
            .focusable(true)
            .drawn_rect_into(&panel_rect)
            .range_value(selected as f64, 0.0, (state.count - 1) as f64)
            .live_range_value(&state.position);
        let mut track = col()
            .key(format!("{}-track", self.key))
            .w_full()
            .h_full()
            .drawn_rect_into(&track_rect)
            .live_offset(state.offset.smooth(k.motion.control));
        let origin = state.phase.origin(selected);
        let first = selected.saturating_sub(offscreen);
        let end = selected.saturating_add(offscreen).saturating_add(1).min(state.count);
        for i in first..end {
            let mut page = col()
                .key(format!("{}-page-{i}", self.key))
                .absolute((i as f32 - origin as f32) * width, 0.0)
                .w_full()
                .h_full()
                .role("group")
                .position_in_set(i + 1, state.count)
                .child(render(i, cx));
            if reduced {
                page = page.opacity(if i == selected { 1.0 } else { 0.0 }).opacity_motion(k.motion.control);
            }
            if i != selected {
                page = page.inert().a11y_hidden();
            }
            track = track.child(page);
        }
        if matches!(state.phase, PagerPhase::Snapping { .. }) {
            let get = self.access.clone();
            let viewport = panel_rect.clone();
            track = track.on_drawn_layout_tx(move |s, rect, tx| {
                let pager = get(s);
                if matches!(pager.phase, PagerPhase::Snapping { .. })
                    && ((rect[0] - viewport.get()[0]) - pager.offset.get()[0]).abs() <= 0.5
                {
                    pager.dispatch(PagerEvent::Settled, None);
                } else {
                    tx.live_only();
                }
            });
        }
        panel = panel.child(track);
        if state.count == 1 {
            return panel;
        }
        let get = self.access.clone();
        let changed = self.changed.clone();
        panel = panel.on_key(move |s, e: &KeyEvent, tx| {
            if e.mods.alt || e.mods.ctrl || e.mods.cmd || e.mods.logo || e.mods.shift {
                return false;
            }
            let pager = get(s);
            let rtl = tx.key_direction() == Direction::Rtl;
            let page = match e.key {
                Key::Home => 0,
                Key::End => pager.count.saturating_sub(1),
                Key::Left | Key::Right if (e.key == Key::Left) != rtl => pager.selected.saturating_sub(1),
                Key::Left | Key::Right => pager.selected.saturating_add(1),
                _ => return false,
            };
            if pager.go_to(page)
                && let Some(change) = &changed
            {
                let selected = pager.selected;
                change(s, selected);
            }
            true
        });
        let velocity = RefCell::new(Velocity::default());
        panel.claims_drag_axis(true).touch_drag_axis(true).on_drag(move |s, d: &mut Drag, tx| {
            let pager = (self.access)(s);
            let before = pager.selected;
            let g = Geometry {
                width: width.max(1.0),
                sign: if d.direction() == Direction::Rtl { -1.0 } else { 1.0 },
                reduced: reduced || offscreen == 0,
                offscreen,
            };
            let event = match d.phase {
                Phase::Down => {
                    *velocity.borrow_mut() = Velocity::default();
                    velocity.borrow_mut().sample(0.0, tx.clock());
                    PagerEvent::Start(track_rect.get()[0] - panel_rect.get()[0])
                }
                Phase::Move => {
                    velocity.borrow_mut().sample(d.dx, tx.clock());
                    PagerEvent::Move(d.dx)
                }
                Phase::Up if d.cancelled() => PagerEvent::Cancel,
                Phase::Up => PagerEvent::Release(velocity.borrow().release(tx.clock())),
            };
            pager.dispatch(event, Some(g));
            if before != pager.selected {
                let selected = pager.selected;
                if let Some(change) = &self.changed {
                    change(s, selected);
                }
            } else if d.phase != Phase::Up {
                tx.live_only();
            }
        })
    }
}

/// A pager backed by a [`TabNav`]. Each tab keeps its own navigation stack.
/// Bind a navigation bar's selected id to `tabs.nav().active_tab()` and call
/// `tabs.select(id)` from the bar's selection handler.
pub struct SwipeableTabView<T, R> {
    nav: TabNav<T, R>,
    pager: PagerState,
}

impl<T: Clone + PartialEq + 'static, R: 'static> SwipeableTabView<T, R> {
    /// Uses the navigator's tab order and initial selection.
    pub fn new(nav: TabNav<T, R>) -> Self {
        let mut pager = PagerState::new(nav.tabs().len());
        if let Some(index) = nav.tabs().iter().position(|(tab, _)| tab == nav.active_tab()) {
            pager.go_to(index);
        }
        Self { nav, pager }
    }

    /// The navigator, including each tab's saved stack.
    pub fn nav(&self) -> &TabNav<T, R> {
        &self.nav
    }

    /// The current page and motion.
    pub fn pager(&self) -> &PagerState {
        &self.pager
    }

    /// Push or pop routes without changing the selected tab.
    pub fn active_stack_mut(&mut self) -> &mut NavStack<R> {
        self.nav.active_stack_mut()
    }

    /// Selects a tab and moves the pager with it. Unknown ids leave both unchanged.
    pub fn select(&mut self, tab: T) -> bool {
        let Some(index) = self.nav.tabs().iter().position(|(id, _)| id == &tab) else { return false };
        self.pager.go_to(index);
        self.nav.select(tab)
    }

    /// Builds a pager whose gestures and keys select the corresponding tab.
    pub fn build<S: 'static>(
        &self,
        key: impl Into<String>,
        label: impl Into<String>,
        access: impl Fn(&mut S) -> &mut Self + 'static,
        k: &Kit,
        cx: &mut Cx<S>,
        mut render: impl FnMut(&T, &NavStack<R>, &mut Cx<S>) -> El,
    ) -> El {
        let get = Rc::new(access);
        let state = get.clone();
        let mut pager = Pager::new(key, label, &self.pager, move |s| &mut state(s).pager);
        pager.changed = Some(Rc::new(move |s, i| {
            let nav = &mut get(s).nav;
            nav.select(nav.tabs()[i].0.clone());
        }));
        pager.build(k, cx, |i, cx| {
            let (tab, stack) = &self.nav.tabs()[i];
            render(tab, stack, cx)
        })
    }
}

#[cfg(test)]
#[path = "pager_tests.rs"]
mod tests;
