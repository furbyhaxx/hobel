use std::cell::{Cell, RefCell};
use std::rc::Rc;

use hobel::machine::Effects;
use hobel::{
    Color, Cursor, Cx, Drag, Edge, El, Live, Phase, ScrollPos, ScrollSource, ScrollSpec, Spring, SpringPair,
    Transition, Tx, col, el, row, text,
};

use super::Velocity;
use crate::{IconButton, IconButtonVariant, Kit};

/// The fraction of the available window height a bottom sheet occupies at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SheetDetent {
    /// Not shown.
    #[default]
    Closed,
    /// Half the available height.
    Half,
    /// The entire available height.
    Full,
    /// A fraction between 0 and 1.
    Fraction(f32),
}

impl SheetDetent {
    /// Returns the normalized fraction. Non-finite custom detents resolve to closed.
    pub fn fraction(self) -> f32 {
        match self {
            Self::Closed => 0.0,
            Self::Half => 0.5,
            Self::Full => 1.0,
            Self::Fraction(f) if f.is_finite() => f.clamp(0.0, 1.0),
            Self::Fraction(_) => 0.0,
        }
    }

    fn at(f: f32) -> Self {
        match f {
            0.0 => Self::Closed,
            0.5 => Self::Half,
            1.0 => Self::Full,
            f => Self::Fraction(f),
        }
    }
}

/// An app request or a gesture delivered to a bottom sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SheetEvent {
    /// Opens or snaps the sheet to a detent.
    Open(SheetDetent),
    /// Dismisses the sheet.
    Close,
    /// Starts dragging from its current fraction.
    DragStart,
    /// Grabs the sheet mid-spring at its drawn fraction.
    Grab(f32),
    /// Moves by `dy` from the press, positive down, over the available `viewport_h`.
    DragMove {
        /// Vertical travel from the press in points.
        dy: f32,
        /// Available height in points.
        viewport_h: f32,
    },
    /// Releases with a velocity in points per second, positive down.
    DragEnd {
        /// Vertical release velocity.
        velocity_y: f32,
        /// Available height in points.
        viewport_h: f32,
    },
    /// Restores the starting detent without dismissing.
    DragCancel,
    /// Moves to the next larger or smaller detent.
    Step(i32),
}

/// What a bottom-sheet transition changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SheetEffect {
    /// The finger moved the sheet without changing the layout detent.
    Track(f32),
    /// The sheet should spring to this detent.
    Snap(SheetDetent),
    /// The sheet was dismissed.
    Dismiss,
}

#[derive(Clone, Copy, Debug)]
enum State {
    Rest(SheetDetent),
    Dragging { detent: SheetDetent, origin: f32, current: f32 },
}

/// App-owned sheet state. Use [`Self::open`] and [`Self::close`] for programmatic changes.
#[derive(Debug)]
pub struct BottomSheetState {
    state: State,
    fraction: Live<f32>,
    offset: Live<[f32; 2]>,
    height: Rc<Cell<f32>>,
    pull: Rc<ScrollPull>,
}

#[derive(Clone, Copy, Debug, Default)]
enum Pull {
    #[default]
    Idle,
    Tracking(f32),
    Released {
        fraction: f32,
        cancelled: bool,
    },
}

#[derive(Debug)]
struct ScrollPull {
    sample: Cell<Pull>,
    release: Live<[f32; 2]>,
}

impl Default for BottomSheetState {
    fn default() -> Self {
        Self::new(SheetDetent::Closed)
    }
}

impl BottomSheetState {
    /// Creates a sheet already at `detent`.
    pub fn new(detent: SheetDetent) -> Self {
        let f = detent.fraction();
        Self {
            state: State::Rest(SheetDetent::at(f)),
            fraction: Live::new(f),
            offset: Live::new([0.0, 0.0]),
            height: Rc::new(Cell::new(0.0)),
            pull: Rc::new(ScrollPull { sample: Cell::new(Pull::Idle), release: Live::new([0.0, 0.0]) }),
        }
    }

    /// Returns the detent which determines the sheet's body layout.
    pub fn detent(&self) -> SheetDetent {
        match self.state {
            State::Rest(d) | State::Dragging { detent: d, .. } => d,
        }
    }

    /// Returns the live target fraction. During a drag it is the fraction held by the finger.
    pub fn fraction(&self) -> f32 {
        self.fraction.get()
    }

    /// Opens or moves to `detent` using the provided `detents` set.
    pub fn open_with(&mut self, detent: SheetDetent, detents: &[f32]) {
        self.step_with(SheetEvent::Open(detent), detents);
    }

    /// Opens or moves to `detent`.
    pub fn open(&mut self, detent: SheetDetent) {
        self.step(SheetEvent::Open(detent));
    }

    /// Dismisses the sheet if shown.
    pub fn close(&mut self) {
        self.step(SheetEvent::Close);
    }

    /// Sends an event using the default half and full detents.
    pub fn step(&mut self, event: SheetEvent) -> Effects<SheetEffect> {
        self.step_with(event, &[0.5, 1.0])
    }

    /// Sends an event with a custom set of detent fractions. Closed is always available.
    pub fn step_with(&mut self, event: SheetEvent, detents: &[f32]) -> Effects<SheetEffect> {
        if matches!(event, SheetEvent::Close | SheetEvent::Open(_)) {
            self.pull.sample.set(Pull::Idle);
        }
        let effects = step(&mut self.state, event, detents);
        for effect in effects.clone() {
            match effect {
                SheetEffect::Track(value) => {
                    self.fraction.snap(value);
                    self.offset.snap(self.offset_at(value));
                }
                SheetEffect::Snap(d) => {
                    let height = self.height.get();
                    let to = d.fraction();
                    let from = self.fraction.get();
                    let speed = match event {
                        SheetEvent::DragEnd { velocity_y, .. } if velocity_y.is_finite() && height > 0.0 => {
                            let v = -velocity_y / height;
                            let delta = to - from;
                            if v * delta > 0.0 { v.clamp(-delta.abs() * 10.0, delta.abs() * 10.0) } else { 0.0 }
                        }
                        _ => 0.0,
                    };
                    if speed == 0.0 {
                        self.fraction.set(to);
                        self.offset.set(self.offset_at(to));
                    } else {
                        self.fraction.set_with_velocity(to, speed);
                        self.offset.set_with_velocity(self.offset_at(to), [0.0, -speed * height]);
                    }
                }
                SheetEffect::Dismiss => {
                    // The exiting view already has the dragged transform. Presence moves it out.
                    self.fraction.set(0.0);
                }
            }
        }
        effects
    }

    fn offset_at(&self, fraction: f32) -> [f32; 2] {
        [0.0, (1.0 - fraction) * self.height.get()]
    }
}

impl ScrollPull {
    fn observe(&self, pos: ScrollPos, height: f32, detent: f32, offset: &Live<[f32; 2]>, fraction: &Live<f32>) {
        if height <= 0.0 {
            return;
        }
        let previous = self.sample.get();
        let next = match (previous, pos.source, -pos.offset[1]) {
            (_, ScrollSource::Direct, distance) if distance > 0.0 => {
                // Invert the scroll view's rubber-band curve (`over * 0.55 / (1 + over * 0.55 / 300)`)
                // so pulling down tracks the finger 1:1 instead of saturating partway down the sheet.
                let c = 0.55_f32;
                let denom = (c * (1.0 - distance / 300.0)).max(0.05);
                let travel = (distance / denom).min(height);
                let f = (detent - travel / height).max(0.0);
                fraction.snap(f);
                offset.snap([0.0, (1.0 - f) * height]);
                Pull::Tracking(f)
            }
            (Pull::Tracking(fraction), ScrollSource::EdgeReturn, _) => Pull::Released { fraction, cancelled: false },
            (Pull::Tracking(_), _, y) if y <= 0.0 => Pull::Released { fraction: detent, cancelled: true },
            (current, _, _) => current,
        };
        self.sample.set(next);
        if matches!((previous, next), (Pull::Tracking(_), Pull::Released { .. })) {
            self.release.snap([2.0 - self.release.get()[0], 0.0]);
        }
    }
}

fn nonzero_detents(detents: &[f32]) -> impl Iterator<Item = f32> + '_ {
    detents.iter().copied().filter(|f| *f > 0.0 && *f <= 1.0)
}

fn step(state: &mut State, event: SheetEvent, detents: &[f32]) -> Effects<SheetEffect> {
    let detent = match *state {
        State::Rest(d) | State::Dragging { detent: d, .. } => d,
    };
    let start = |origin: f32| State::Dragging { detent, origin, current: origin };
    let stops = || std::iter::once(0.0).chain(nonzero_detents(detents));
    let snap = |state: &mut State, f: f32| {
        let next = SheetDetent::at(f);
        *state = State::Rest(next);
        if f == 0.0 { Effects::one(SheetEffect::Dismiss) } else { Effects::one(SheetEffect::Snap(next)) }
    };
    match (*state, event) {
        (State::Rest(d), SheetEvent::Close | SheetEvent::Open(SheetDetent::Closed)) if d == SheetDetent::Closed => {
            Effects::none()
        }
        (_, SheetEvent::Close) => snap(state, 0.0),
        (State::Rest(d), SheetEvent::Open(next)) if next.fraction() == d.fraction() => Effects::none(),
        (_, SheetEvent::Open(d)) => snap(state, d.fraction()),
        (State::Rest(d), SheetEvent::DragStart) if d != SheetDetent::Closed => {
            *state = start(d.fraction());
            Effects::none()
        }
        (State::Rest(d), SheetEvent::Grab(fraction)) if d != SheetDetent::Closed && fraction.is_finite() => {
            let fraction = fraction.clamp(0.0, 1.0);
            *state = start(fraction);
            Effects::one(SheetEffect::Track(fraction))
        }
        (State::Dragging { origin, current, .. }, SheetEvent::DragMove { dy, viewport_h })
            if dy.is_finite() && viewport_h.is_finite() && viewport_h > 0.0 =>
        {
            let max = nonzero_detents(detents).fold(detent.fraction(), f32::max);
            let f = (origin - dy / viewport_h).clamp(0.0, max);
            if f == current {
                return Effects::none();
            }
            *state = State::Dragging { detent, origin, current: f };
            Effects::one(SheetEffect::Track(f))
        }
        (State::Dragging { current, .. }, SheetEvent::DragEnd { velocity_y, viewport_h }) => {
            let projected = if velocity_y.is_finite() && viewport_h.is_finite() && viewport_h > 0.0 {
                current - velocity_y * 0.20 / viewport_h
            } else {
                current
            }
            .clamp(0.0, 1.0);
            let single_detent = nonzero_detents(detents).count() <= 1;
            let f = if (velocity_y >= 1200.0 && projected < 0.20)
                || (single_detent
                    && ((velocity_y >= 700.0 && current < detent.fraction() - 0.12)
                        || current <= detent.fraction() * 0.72))
            {
                0.0
            } else {
                stops()
                    .chain(std::iter::once(detent.fraction()))
                    .min_by(|a, b| (a - projected).abs().total_cmp(&(b - projected).abs()))
                    .unwrap_or(0.0)
            };
            snap(state, f)
        }
        (State::Dragging { .. }, SheetEvent::DragCancel) => snap(state, detent.fraction()),
        (_, SheetEvent::Step(dir)) if dir != 0 => {
            let f = detent.fraction();
            let next = if dir > 0 {
                stops().filter(|d| *d > f).min_by(f32::total_cmp)
            } else {
                stops().filter(|d| *d < f).max_by(f32::total_cmp)
            };
            next.map_or_else(Effects::none, |f| snap(state, f))
        }
        _ => Effects::none(),
    }
}

type Access<S> = dyn for<'a> Fn(&'a mut S) -> &'a mut BottomSheetState;
type EventHandler<S> = dyn Fn(&mut S, SheetEvent, &mut Tx);
type CloseHandler<S> = dyn Fn(&mut S, &mut Tx);

/// A modal or persistent sheet. Mount it from the view and bind its state to enable gestures.
/// The handle moves the sheet directly; overflowing body content scrolls first and a pull
/// beyond its top edge moves the sheet as well.
///
/// ```
/// use hobel::{Cx, El, text};
/// use hobel_kit::{BottomSheet, BottomSheetState, Kit};
/// fn view(sheet: &BottomSheetState, cx: &mut Cx<BottomSheetState>) -> El {
///     let kit = Kit::for_cx(cx.system_dark(), cx);
///     BottomSheet::new("options", sheet).title("Options").bind(|sheet| sheet)
///         .child(text("Playback options")).mount(&kit, cx);
///     text("Library")
/// }
/// ```
#[derive(Clone, Copy)]
enum SheetSurface {
    Theme,
    Solid(Color),
    Gradient(Color, Color),
}

pub struct BottomSheet<'a, S> {
    key: String,
    state: &'a BottomSheetState,
    title: String,
    children: Vec<El>,
    footer: Option<El>,
    detents: Vec<f32>,
    handle: bool,
    chromeless: bool,
    surface: SheetSurface,
    modal: bool,
    width: Option<f32>,
    access: Option<Rc<Access<S>>>,
    event: Option<Rc<EventHandler<S>>>,
    close: Option<Rc<CloseHandler<S>>>,
}

impl<'a, S: 'static> BottomSheet<'a, S> {
    /// Creates a modal sheet with half and full detents and a drag handle.
    pub fn new(key: impl Into<String>, state: &'a BottomSheetState) -> Self {
        Self {
            key: key.into(),
            state,
            title: String::new(),
            children: Vec::new(),
            footer: None,
            detents: vec![0.5, 1.0],
            handle: true,
            chromeless: false,
            surface: SheetSurface::Theme,
            modal: true,
            width: None,
            access: None,
            event: None,
            close: None,
        }
    }

    /// Sets the visible title and accessible name of the sheet.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Hides the text title and close button row, leaving only the centered grabber pill over
    /// full-bleed sheet content. [`Self::title`] still supplies the dialog's accessible label.
    pub fn chromeless(mut self) -> Self {
        self.chromeless = true;
        self
    }

    /// Overrides the sheet panel's surface fill with a custom solid color.
    pub fn surface_fill(mut self, color: Color) -> Self {
        self.surface = SheetSurface::Solid(color);
        self
    }

    /// Overrides the sheet panel's surface fill with a vertical top-to-bottom gradient.
    pub fn surface_gradient(mut self, top: Color, bottom: Color) -> Self {
        self.surface = SheetSurface::Gradient(top, bottom);
        self
    }

    /// Replaces the open detents with positive fractions up to 1, ignoring invalid values.
    pub fn detents(mut self, detents: &[f32]) -> Self {
        let valid: Vec<_> = nonzero_detents(detents).collect();
        if !valid.is_empty() {
            self.detents = valid;
        }
        self
    }

    /// Shows or hides the visual drag handle. The header still accepts drags.
    pub fn drag_handle(mut self, show: bool) -> Self {
        self.handle = show;
        self
    }

    /// Makes the sheet persistent: no scrim or focus trap; input outside remains available.
    pub fn persistent(mut self) -> Self {
        self.modal = false;
        self
    }

    /// Limits the width in points; the sheet stays centered.
    pub fn max_width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = Some(width);
        }
        self
    }

    /// Adds content to the scrollable sheet body.
    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    /// Sets the footer below the scrolling body.
    pub fn footer(mut self, footer: El) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Binds the sheet to app state so it can apply gestures and dismissal automatically.
    pub fn bind(mut self, access: impl for<'b> Fn(&'b mut S) -> &'b mut BottomSheetState + 'static) -> Self {
        self.access = Some(Rc::new(access));
        self
    }

    /// Receives gesture and dismissal events. Without [`Self::bind`], pass these to the state yourself.
    /// For manual routing, prefer [`Self::on_event_tx`] to keep drag moves live-only.
    pub fn on_event(self, f: impl Fn(&mut S, SheetEvent) + 'static) -> Self {
        self.on_event_tx(move |s, e, _| f(s, e))
    }

    /// Like [`Self::on_event`], with access to the transaction.
    pub fn on_event_tx(mut self, f: impl Fn(&mut S, SheetEvent, &mut Tx) + 'static) -> Self {
        self.event = Some(Rc::new(f));
        self
    }

    /// Runs on dismissal through the sheet. Without a binding, use this to close the state.
    pub fn on_close(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.close = Some(Rc::new(move |s, _| f(s)));
        self
    }

    /// Mounts the sheet into the window's overlay collector, using the current usable window size.
    pub fn mount(self, k: &Kit, cx: &mut Cx<S>) {
        if self.state.detent() == SheetDetent::Closed {
            return;
        }
        let (_, h) = cx.window_size();
        let [top, _, bottom, _] = cx.safe_area();
        let keyboard = cx.keyboard_inset();
        let height = (h - top - keyboard).max(0.0);
        let bottom_pad = if keyboard > 0.0 { 0.0 } else { bottom };
        let reduced = cx.is_reduced_motion();
        if let Some(overlay) = self.render(k, Some(height), bottom_pad, reduced) {
            cx.push_overlay(overlay);
        }
    }

    /// Adds the sheet to an explicit overlay list for [`crate::root`].
    pub fn build(self, k: &Kit, layer: &mut Vec<El>) {
        if let Some(overlay) = self.render(k, None, 0.0, false) {
            layer.push(overlay);
        }
    }

    fn render(self, k: &Kit, height: Option<f32>, bottom_safe_pad: f32, reduced: bool) -> Option<El> {
        let detent = self.state.detent().fraction();
        if detent == 0.0 {
            return None;
        }
        let spring = if reduced { Spring::NONE } else { k.motion.overlay };
        let resize = if reduced { Spring::NONE } else { k.motion.disclosure };
        if let Some(h) = height
            && self.state.height.replace(h) != h
        {
            self.state.offset.snap(self.state.offset_at(self.state.fraction()));
        }
        let mut content = col().key("sheet-content").w_full().h_frac(detent).min_h(0.0);
        let send =
            Rc::new(Dispatch { access: self.access, event: self.event, close: self.close, detents: self.detents });
        let can_drag = send.access.is_some() || send.event.is_some();
        let dismissible = can_drag || send.close.is_some();
        let viewport_rect = Live::new([0.0; 4]);
        let panel_rect = Live::new([0.0; 4]);
        let mut header = col().key("sheet-header").w_full();
        if self.handle {
            let pill_color = if self.chromeless {
                k.c.white.alpha(if k.dark { 0.34 } else { 0.45 })
            } else if k.dark {
                k.c.white.alpha(0.24)
            } else {
                k.c.black.alpha(0.20)
            };
            let hold = row()
                .key("sheet-handle")
                .w_full()
                .h(24.0)
                .center()
                .child(el().size(36.0, 4.0).radius(999.0).fill(pill_color).a11y_hidden());
            header = header.child(if can_drag { hold.cursor(Cursor::Grab) } else { hold });
        }
        if !self.chromeless && (!self.title.is_empty() || dismissible) {
            let mut title = row()
                .w_full()
                .center_y()
                .px(16.0)
                .gap(8.0)
                .min_h(44.0)
                .child(text(self.title.clone()).grow(1.0).wrap().font(k.ty.body_medium).color(k.c.text_base));
            if dismissible {
                let close = send.clone();
                title = title.child(
                    IconButton::new(k.glyph.close)
                        .variant(IconButtonVariant::Ghost)
                        .label(hobel::labels::label(hobel::Label::Close))
                        .on_press_tx(move |s, tx| close.send(s, SheetEvent::Close, tx))
                        .build(k)
                        .size(44.0, 44.0)
                        .key("sheet-close"),
                );
            }
            header = header.child(title);
        }
        let geometry = self.state.height.clone();
        let body = col()
            .key("sheet-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .token_motion(resize)
            .scroll(ScrollSpec::default())
            .scroll_margin(crate::controls::text_input::CARET_MARGIN)
            .label(self.title.clone())
            .focusable(true)
            .children(self.children);
        let (body, release) = if can_drag && !reduced {
            let pull = self.state.pull.clone();
            let fraction = self.state.fraction.clone();
            let offset = self.state.offset.clone();
            let height = geometry.clone();
            let body = body.on_scroll_offset(move |pos| pull.observe(pos, height.get(), detent, &offset, &fraction));
            let pull = self.state.pull.clone();
            let dismiss = send.clone();
            let height = geometry.clone();
            let release = el()
                .absolute(0.0, 0.0)
                .size(1.0, 1.0)
                .a11y_hidden()
                .transition(Transition::none())
                .live_offset(&self.state.pull.release)
                .on_drawn_layout_tx(move |s, _, tx| {
                    if let Pull::Released { fraction, cancelled } = pull.sample.get() {
                        pull.sample.set(Pull::Idle);
                        let event = if cancelled {
                            SheetEvent::DragCancel
                        } else {
                            SheetEvent::DragEnd { velocity_y: 0.0, viewport_h: height.get() }
                        };
                        dismiss.send_many(s, [SheetEvent::Grab(fraction), event], tx);
                    } else {
                        tx.live_only();
                    }
                });
            (body, Some(release))
        } else {
            (body, None)
        };
        content = content
            .pb(bottom_safe_pad)
            .token_motion(resize)
            .child(header)
            .child(body)
            .children(self.footer.map(|f| f.w_full().token_motion(resize)));
        let mut surface = col()
            .key(self.key.clone())
            .w_full()
            .h_full()
            .min_h(0.0)
            .label(self.title.clone())
            .role(if self.modal { "dialog" } else { "region" })
            .corners([28.0, 28.0, 0.0, 0.0])
            .continuous_corners()
            .live_offset(self.state.offset.smooth(spring))
            .drawn_rect_into(&panel_rect)
            .transition(if reduced {
                Transition::none()
            } else {
                let t = Transition::move_edge(Edge::Bottom)
                    .springs(SpringPair { enter: spring, exit: spring });
                if cfg!(target_os = "android") { t } else { t.fade_last(0.1) }
            })
            .child(content);
        if !cfg!(target_os = "android") {
            surface = surface.clip_corners([28.0, 28.0, 0.0, 0.0]);
        }
        surface = match self.surface {
            SheetSurface::Theme => surface.fill(k.c.layer_01),
            SheetSurface::Solid(c) => surface.fill(c),
            SheetSurface::Gradient(top, bottom) => surface.gradient(top, bottom),
        };
        if k.dark {
            surface = surface.border_sides([1.0, 0.0, 0.0, 0.0], k.c.white.alpha(0.08));
        }
        let mut panel = k.elevate(surface, &k.elevation.overlay).hit();
        if let Some(w) = self.width {
            panel = panel.max_w(w);
        }

        if height.is_none() {
            let offset = self.state.offset.clone();
            let fraction = self.state.fraction.clone();
            let geometry = geometry.clone();
            panel = panel.on_layout_any(move |[_, _, _, h], tx| {
                if geometry.replace(h) != h {
                    offset.snap([0.0, (1.0 - fraction.get()) * h]);
                }
                tx.live_only();
            });
        }
        if can_drag {
            let send = send.clone();
            let velocity = RefCell::new(Velocity::default());
            let viewport_rect = viewport_rect.clone();
            panel = panel.claims_drag_axis(false).touch_drag_axis(false).on_drag(move |s, d: &mut Drag, tx| {
                let height = geometry.get().max(d.h);
                match d.phase {
                    Phase::Down => {
                        *velocity.borrow_mut() = Velocity::default();
                        velocity.borrow_mut().sample(0.0, tx.clock());
                        geometry.set(height);
                        let origin = 1.0 - (panel_rect.get()[1] - viewport_rect.get()[1]) / height;
                        let target = send.access.as_ref().map_or(detent, |get| get(s).fraction());
                        if height > 0.0 && (origin - target).abs() * height > 1.0 {
                            send.send(s, SheetEvent::Grab(origin), tx);
                        } else {
                            send.send(s, SheetEvent::DragStart, tx);
                        }
                    }
                    Phase::Move => {
                        velocity.borrow_mut().sample(d.dy, tx.clock());
                        send.send(s, SheetEvent::DragMove { dy: d.dy, viewport_h: height }, tx);
                    }
                    Phase::Up if d.escaped() => send.send(s, SheetEvent::Close, tx),
                    Phase::Up if d.cancelled() => send.send(s, SheetEvent::DragCancel, tx),
                    Phase::Up => send.send(
                        s,
                        SheetEvent::DragEnd { velocity_y: velocity.borrow().release(tx.clock()), viewport_h: height },
                        tx,
                    ),
                }
            });
        }
        if can_drag && !self.title.trim().is_empty() {
            let up = send.clone();
            let down = send.clone();
            panel = panel
                .a11y_action("expand", hobel::labels::label(hobel::Label::Maximize), move |s, tx| {
                    up.send(s, SheetEvent::Step(1), tx)
                })
                .a11y_action("collapse", hobel::labels::label(hobel::Label::Minimize), move |s, tx| {
                    down.send(s, SheetEvent::Step(-1), tx)
                });
        }
        if self.modal {
            panel = if dismissible {
                panel.modal_tx(true, move |s, tx| send.send(s, SheetEvent::Close, tx))
            } else {
                panel.modal_trap()
            };
        } else if dismissible {
            panel = panel.on_escape(move |s, tx| send.send(s, SheetEvent::Close, tx));
        }
        let scrim = self.modal.then(|| {
            let scrim_fill = k.c.black.alpha(if k.dark { 0.55 } else { 0.36 });
            el().absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .a11y_hidden()
                .key("sheet-scrim")
                .fill(scrim_fill)
                .live_opacity(self.state.fraction.smooth(spring))
                .transition(Transition::opacity().springs(SpringPair { enter: spring, exit: spring }))
        });
        Some(
            col()
                .key(format!("{}-overlay", self.key))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .children(scrim)
                .children(release)
                .child(
                    col()
                        .key("sheet-insets")
                        .w_full()
                        .h_full()
                        .window_inset_padding([0.0, 0.0, -bottom_safe_pad, 0.0])
                        .child(
                        col()
                            .key("sheet-viewport")
                            .w_full()
                            .grow(1.0)
                            .min_h(0.0)
                            .items_center()
                            .clip_soft(0.0)
                            .drawn_rect_into(&viewport_rect)
                            .child(panel),
                    ),
                ),
        )
    }
}

struct Dispatch<S> {
    access: Option<Rc<Access<S>>>,
    event: Option<Rc<EventHandler<S>>>,
    close: Option<Rc<CloseHandler<S>>>,
    detents: Vec<f32>,
}

impl<S> Dispatch<S> {
    fn send(&self, s: &mut S, event: SheetEvent, tx: &mut Tx) {
        self.send_many(s, [event], tx);
    }

    fn send_many(&self, s: &mut S, events: impl IntoIterator<Item = SheetEvent>, tx: &mut Tx) {
        if let Some(access) = &self.access {
            let old = access(s).detent();
            let mut dismissed = false;
            for event in events {
                let effects = access(s).step_with(event, &self.detents);
                dismissed |= effects.into_iter().any(|effect| effect == SheetEffect::Dismiss);
                if let Some(handler) = &self.event {
                    handler(s, event, tx);
                }
            }
            if old == access(s).detent() && !dismissed && self.event.is_none() {
                tx.live_only();
            }
            if dismissed && let Some(close) = &self.close {
                close(s, tx);
            }
        } else {
            for event in events {
                if event == SheetEvent::Close
                    && let Some(close) = &self.close
                {
                    close(s, tx);
                }
                if let Some(handler) = &self.event {
                    handler(s, event, tx);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "sheet_tests.rs"]
mod tests;
