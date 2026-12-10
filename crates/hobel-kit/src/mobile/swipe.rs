use std::cell::RefCell;
use std::rc::Rc;

use hobel::machine::Effects;
use hobel::{Align, Direction, Drag, El, Icon, Key, KeyEvent, Live, Phase, Transition, Tx, col, icon, row, text};

use super::Velocity;
use crate::Kit;

const ACTION_WIDTH: f32 = 80.0;

/// Which side of a swipeable row is revealed, in reading order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeSide {
    /// The start edge (right in RTL).
    Leading,
    /// The end edge (left in RTL).
    Trailing,
}

/// Input to the swipe-row state machine. Travel is positive towards the trailing edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SwipeEvent {
    /// Grabs the row from its current drawn offset in logical points.
    Start(f32),
    /// Moves the row by this much travel since the press.
    Move(f32),
    /// Releases with this velocity in logical points per second.
    End(f32),
    /// Cancels the drag and restores the previous reveal.
    Cancel,
    /// Reveals one side, or closes the row with `None`.
    Reveal(Option<SwipeSide>),
}

/// A swipe-row transition's presentation effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SwipeEffect {
    /// Tracks the finger at this offset.
    Track(f32),
    /// Springs to this offset, starting with the release velocity.
    Settle {
        /// Target offset in logical points.
        offset: f32,
        /// Initial speed in logical points per second.
        velocity: f32,
    },
}

#[derive(Clone, Copy, Debug, Default)]
enum State {
    #[default]
    Closed,
    Open(SwipeSide),
    Dragging {
        was: Option<SwipeSide>,
        origin: f32,
        current: f32,
    },
}

/// Keep one swipe state per stable row ID, not per index in a changing list.
#[derive(Debug)]
pub struct SwipeActionState {
    state: State,
    offset: Live<[f32; 2]>,
}

impl Default for SwipeActionState {
    fn default() -> Self {
        Self { state: State::Closed, offset: Live::new([0.0, 0.0]) }
    }
}

impl SwipeActionState {
    /// Which side remains open when the row is not being dragged.
    pub fn open_side(&self) -> Option<SwipeSide> {
        match self.state {
            State::Closed => None,
            State::Open(side) => Some(side),
            State::Dragging { was, .. } => was,
        }
    }

    /// Applies the swipe event. Widths are the available actions on each side in points.
    pub fn step(&mut self, event: SwipeEvent, leading: f32, trailing: f32) -> Effects<SwipeEffect> {
        self.step_in(event, [leading, trailing], 1.0)
    }

    fn step_in(&mut self, event: SwipeEvent, widths: [f32; 2], direction: f32) -> Effects<SwipeEffect> {
        let widths = widths.map(crate::tokens::metrics::non_neg);
        let effects = step(&mut self.state, event, widths);
        for effect in effects.clone() {
            match effect {
                SwipeEffect::Track(x) => {
                    self.offset.snap([x * direction, 0.0]);
                }
                SwipeEffect::Settle { offset, velocity } => {
                    self.offset.set_with_velocity([offset * direction, 0.0], [velocity * direction, 0.0]);
                }
            }
        }
        effects
    }

    /// Closes the row, including if it was being dragged.
    pub fn close(&mut self) {
        self.step(SwipeEvent::Reveal(None), 0.0, 0.0);
    }
}

fn step(state: &mut State, event: SwipeEvent, [leading, trailing]: [f32; 2]) -> Effects<SwipeEffect> {
    let position = |side| match side {
        Some(SwipeSide::Leading) => leading,
        Some(SwipeSide::Trailing) => -trailing,
        None => 0.0,
    };
    let settle = |state: &mut State, side, velocity| {
        let offset = position(side);
        *state = match side {
            Some(side) if offset != 0.0 => State::Open(side),
            _ => State::Closed,
        };
        Effects::one(SwipeEffect::Settle { offset, velocity })
    };
    match (*state, event) {
        (State::Closed | State::Open(_), SwipeEvent::Start(x)) if x.is_finite() => {
            let origin = x.clamp(-trailing, leading);
            let was = match *state {
                State::Open(s) => Some(s),
                _ => None,
            };
            *state = State::Dragging { was, origin, current: origin };
            Effects::one(SwipeEffect::Track(origin))
        }
        (State::Dragging { was, origin, current }, SwipeEvent::Move(dx)) if dx.is_finite() => {
            let next = (origin + dx).clamp(-trailing, leading);
            *state = State::Dragging { was, origin, current: next };
            if current == next { Effects::none() } else { Effects::one(SwipeEffect::Track(next)) }
        }
        (State::Dragging { current, .. }, SwipeEvent::End(v)) => {
            let v = if v.is_finite() { v.clamp(-1800.0, 1800.0) } else { 0.0 };
            let projected = current + v * 0.12;
            let side = if leading > 0.0 && projected > leading * 0.5 {
                Some(SwipeSide::Leading)
            } else if trailing > 0.0 && projected < -trailing * 0.5 {
                Some(SwipeSide::Trailing)
            } else {
                None
            };
            let distance = position(side) - current;
            // Don't throw the panel through its stop when the finger was already past it.
            let velocity = if distance * v > 0.0 { v.clamp(-distance.abs() * 8.0, distance.abs() * 8.0) } else { 0.0 };
            settle(state, side, velocity)
        }
        (State::Dragging { was, .. }, SwipeEvent::Cancel) => settle(state, was, 0.0),
        (_, SwipeEvent::Reveal(side)) => settle(state, side, 0.0),
        _ => Effects::none(),
    }
}

type Access<S> = dyn for<'a> Fn(&'a mut S) -> &'a mut SwipeActionState;
type Activate<S> = dyn Fn(&mut S, &mut Tx);

/// One action behind a [`SwipeActionRow`]. Its ID must be unique in the row.
pub struct SwipeAction<S> {
    id: String,
    label: String,
    icon: Option<&'static Icon>,
    destructive: bool,
    activate: Rc<Activate<S>>,
}

impl<S: 'static> SwipeAction<S> {
    /// Creates a labelled action, available by touch, keyboard and assistive technology.
    pub fn new(id: impl Into<String>, label: impl Into<String>, f: impl Fn(&mut S) + 'static) -> Self {
        Self { id: id.into(), label: label.into(), icon: None, destructive: false, activate: Rc::new(move |s, _| f(s)) }
    }

    /// Shows a glyph above the action label.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Uses the theme's danger colors.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }
}

/// A row that slides aside to reveal actions. Focus the row and use Left/Right to reveal
/// actions, Tab to reach them, and Escape to close them. Screen readers also get named custom
/// actions even while the row is closed.
pub struct SwipeActionRow<'a, S> {
    key: String,
    label: String,
    state: &'a SwipeActionState,
    access: Rc<Access<S>>,
    content: El,
    leading: Vec<SwipeAction<S>>,
    trailing: Vec<SwipeAction<S>>,
}

impl<'a, S: 'static> SwipeActionRow<'a, S> {
    /// Wraps `content` and binds the row to its app-owned state.
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        state: &'a SwipeActionState,
        access: impl for<'b> Fn(&'b mut S) -> &'b mut SwipeActionState + 'static,
        content: El,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            state,
            access: Rc::new(access),
            content,
            leading: Vec::new(),
            trailing: Vec::new(),
        }
    }

    /// Appends an action on the leading side.
    pub fn leading(mut self, action: SwipeAction<S>) -> Self {
        self.leading.push(action);
        self
    }

    /// Appends an action on the trailing side.
    pub fn trailing(mut self, action: SwipeAction<S>) -> Self {
        self.trailing.push(action);
        self
    }

    /// Builds the row, letting a vertical list scroll through vertical gestures.
    pub fn build(self, k: &Kit) -> El {
        let mut panel = col().key(self.key.clone()).w_full().min_h(48.0).clip_soft(0.0);
        if self.leading.is_empty() && self.trailing.is_empty() {
            return panel.child(self.content);
        }

        let widths = [self.leading.len() as f32 * ACTION_WIDTH, self.trailing.len() as f32 * ACTION_WIDTH];
        let open = self.state.open_side();
        let content_key = format!("{}-content", self.key);
        let get = self.access.clone();
        let key_target = self.key.clone();
        let panel_rect = Live::new([0.0; 4]);
        let content_rect = Live::new([0.0; 4]);
        let front = col()
            .key(content_key)
            .w_full()
            .min_h(48.0)
            .fill(k.c.bg_base)
            .live_offset(self.state.offset.smooth(k.motion.control))
            .drawn_rect_into(&content_rect)
            .hit()
            .child(self.content);
        panel =
            k.focus_ring(panel, 2.0, -2.0).role("group").label(self.label).focusable(true).drawn_rect_into(&panel_rect);
        let direction = |d| if d == Direction::Rtl { -1.0 } else { 1.0 };
        panel = panel.on_key(move |s, e: &KeyEvent, tx| {
            if e.mods.alt || e.mods.cmd || e.mods.ctrl || e.mods.logo || e.mods.shift {
                return false;
            }
            let sign = direction(tx.key_direction());
            let side = match e.key {
                Key::Right => Some(if sign == 1.0 { SwipeSide::Leading } else { SwipeSide::Trailing }),
                Key::Left => Some(if sign == 1.0 { SwipeSide::Trailing } else { SwipeSide::Leading }),
                Key::Escape if get(s).open_side().is_some() => None,
                _ => return false,
            };
            if side.is_some_and(|side| widths[usize::from(side == SwipeSide::Trailing)] == 0.0) {
                return false;
            }
            get(s).step_in(SwipeEvent::Reveal(side), widths, sign);
            if side.is_none() {
                tx.focus(key_target.clone(), true);
            }
            true
        });

        let get = self.access.clone();
        let velocity = RefCell::new(Velocity::default());
        panel = panel.claims_drag_axis(true).touch_drag_axis(true).on_drag(move |s, d: &mut Drag, tx| {
            let sign = direction(d.direction());
            let state = get(s);
            let before = state.open_side();
            let event = match d.phase {
                Phase::Down => {
                    *velocity.borrow_mut() = Velocity::default();
                    velocity.borrow_mut().sample(0.0, tx.clock());
                    SwipeEvent::Start((content_rect.get()[0] - panel_rect.get()[0]) * sign)
                }
                Phase::Move => {
                    velocity.borrow_mut().sample(d.dx * sign, tx.clock());
                    SwipeEvent::Move(d.dx * sign)
                }
                Phase::Up if d.cancelled() => SwipeEvent::Cancel,
                Phase::Up => SwipeEvent::End(velocity.borrow().release(tx.clock())),
            };
            state.step_in(event, widths, sign);
            if before == state.open_side() {
                tx.live_only();
            }
        });

        let rails = [(SwipeSide::Leading, self.leading), (SwipeSide::Trailing, self.trailing)];
        for (side, actions) in rails {
            if actions.is_empty() {
                continue;
            }
            let shown = open == Some(side);
            let mut rail = row()
                .key(if side == SwipeSide::Leading { "swipe-leading" } else { "swipe-trailing" })
                .transition(Transition::none());
            rail = if side == SwipeSide::Leading {
                rail.pin(Some(0.0), Some(0.0), None, Some(0.0))
            } else {
                rail.pin(None, Some(0.0), Some(0.0), Some(0.0))
            };
            for action in actions {
                let get = self.access.clone();
                let call = action.activate;
                let restore = self.key.clone();
                let invoke = move |s: &mut S, tx: &mut Tx| {
                    get(s).close();
                    if tx.focused().is_some() {
                        tx.focus(restore.clone(), tx.focus_visible());
                    }
                    call(s, tx);
                };
                panel = panel.a11y_action(action.id.clone(), action.label.clone(), invoke.clone());
                let (fill, ink) =
                    if action.destructive { (k.c.danger.bg, k.c.danger.fg) } else { (k.c.layer_03, k.c.text_base) };
                let tile = col()
                    .key(action.id)
                    .w(ACTION_WIDTH)
                    .h_full()
                    .center()
                    .gap(3.0)
                    .px(4.0)
                    .fill(fill)
                    .children(action.icon.map(|g| icon(g, 18.0).color(ink).a11y_hidden()))
                    .child(
                        text(action.label.clone())
                            .w_full()
                            .align(Align::Center)
                            .font(k.ty.small_medium)
                            .color(ink)
                            .truncate(),
                    );
                rail = rail.child(if shown {
                    k.focus_ring(k.interactive(tile), 2.0, -2.0).role("button").label(action.label).on_press_tx(invoke)
                } else {
                    tile.inert()
                });
            }
            panel = panel.child(rail);
        }
        panel.child(front)
    }
}

#[cfg(test)]
#[path = "swipe_tests.rs"]
mod tests;
