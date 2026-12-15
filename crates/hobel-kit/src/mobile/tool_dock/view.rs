use std::rc::Rc;

use hobel::{Align, Cursor, Cx, Direction, Drag, El, Icon, Key, Label, Phase, Tx, col, el, icon, labels, row, text};

use super::ToolDockState;
use super::machine::{Effect, Event};
use crate::Kit;

const DOCK_HEIGHT: f32 = 56.0;
const TARGET_SIZE: f32 = 44.0;

/// Where the dock sits relative to its workspace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolDockPlacement {
    /// Below the workspace; adds the window's bottom safe area.
    #[default]
    Bottom,
    /// Above the workspace, inside its existing top chrome and safe area.
    Top,
}

/// An optional status badge on a dock tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolDockBadge {
    /// Shows a small attention dot.
    Dot,
    /// Shows a numeric count.
    Count(u32),
}

/// Stable identity, label and optional glyph and badge for one dock tool.
#[derive(Clone, Debug)]
pub struct ToolDockItem {
    id: String,
    label: String,
    glyph: Option<&'static Icon>,
    badge: Option<ToolDockBadge>,
}

impl ToolDockItem {
    /// Creates a text-labelled tool. Its ID must be unique in the dock.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self { id: id.into(), label: label.into(), glyph: None, badge: None }
    }

    /// Returns the tool's stable ID.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Adds a glyph above the label.
    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// Adds a status badge to the tool.
    pub fn badge(mut self, badge: ToolDockBadge) -> Self {
        self.badge = Some(badge);
        self
    }
}

/// An action for the application that owns the dock's tools and selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolDockEvent {
    /// Select the tool at this index.
    Select(usize),
    /// Reorder the tools, for example with [`crate::move_item`].
    Move {
        /// Index before reordering.
        from: usize,
        /// Index where the tool will land.
        to: usize,
    },
}

type Access<S> = dyn Fn(&mut S) -> &mut ToolDockState;
type Handle<S> = dyn Fn(&mut S, ToolDockEvent, &mut Tx);
type Press<S> = dyn Fn(&mut S, &mut Tx);

struct Tabs<S> {
    count: usize,
    label: String,
    open: Box<Press<S>>,
}

struct Dispatch<S> {
    access: Box<Access<S>>,
    handle: Box<Handle<S>>,
}

/// A tool switcher with a one-shot hold-to-reorder gesture and equivalent non-pointer actions.
///
/// Put the built view above or below the workspace. Feed the current window clock to
/// [`ToolDockState::poll`] from the app's poll hook to show the insertion preview on hold.
/// Keyboard users can move the focused tool with Alt+Left/Right; assistive technologies also
/// get labelled move actions. Handle emitted moves with [`crate::move_item`] on the item order.
pub struct ToolDock<'a, S> {
    key: String,
    label: String,
    state: &'a ToolDockState,
    items: &'a [ToolDockItem],
    active: Option<&'a str>,
    placement: ToolDockPlacement,
    tabs: Option<Tabs<S>>,
    reorder_labels: [&'a str; 2],
    send: Dispatch<S>,
}

impl<'a, S: 'static> ToolDock<'a, S> {
    /// Creates a bottom dock. `access` binds its gesture state; `handle` applies selections and moves.
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        state: &'a ToolDockState,
        items: &'a [ToolDockItem],
        access: impl Fn(&mut S) -> &mut ToolDockState + 'static,
        handle: impl Fn(&mut S, ToolDockEvent, &mut Tx) + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            state,
            items,
            active: None,
            placement: ToolDockPlacement::Bottom,
            tabs: None,
            reorder_labels: ["Move earlier", "Move later"],
            send: Dispatch { access: Box::new(access), handle: Box::new(handle) },
        }
    }

    /// Highlights the tool with this stable ID, regardless of its position in the dock.
    pub fn active(mut self, id: &'a str) -> Self {
        self.active = Some(id);
        self
    }

    /// Sets which slot in the workspace this dock will occupy.
    pub fn placement(mut self, placement: ToolDockPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Sets localized accessibility names for the earlier and later move actions.
    pub fn reorder_labels(mut self, earlier: &'a str, later: &'a str) -> Self {
        self.reorder_labels = [earlier, later];
        self
    }

    /// Adds a trailing count pill that opens the application's tabs sheet.
    pub fn tabs_sheet(
        mut self,
        count: usize,
        label: impl Into<String>,
        open: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.tabs = Some(Tabs { count, label: label.into(), open: Box::new(open) });
        self
    }

    /// Builds the dock, or returns `None` to leave its slot empty while the keyboard is up.
    pub fn build(self, k: &Kit, cx: &Cx<S>) -> Option<El> {
        if cx.keyboard_inset() > 0.0 {
            return None;
        }
        let Self { key, label, state, items, active, placement, tabs, reorder_labels, send } = self;
        let bottom = matches!(placement, ToolDockPlacement::Bottom);
        let safe_bottom = if bottom { cx.safe_area()[2] } else { 0.0 };
        let send = Rc::new(send);
        let count = items.len();
        let preview = state.preview();
        let mut list = row().w_full().min_w(TARGET_SIZE * count as f32).h(DOCK_HEIGHT).center_y();
        for (index, item) in items.iter().enumerate() {
            let selected = active == Some(item.id());
            let mut tile = item.tile(k, selected, bottom).key(format!("{key}-tool-{}", item.id())).grow(1.0);
            if let Some((from, to)) = preview {
                if from == index {
                    tile = tile.fill(k.c.layer_03);
                }
                if to == index && from != to {
                    tile = tile.child(insertion_marker(k, to > from, format!("{key}-insertion")));
                }
            }
            list = list.child(send.bind(tile, index, count, reorder_labels));
        }
        let line = el()
            .h(1.0)
            .fill(k.c.border_muted)
            .pin(Some(0.0), bottom.then_some(0.0), Some(0.0), (!bottom).then_some(0.0))
            .a11y_hidden();
        Some(
            col().w_full().key(key.clone()).fill(k.c.layer_01).pb(safe_bottom).role("toolbar").label(label).child(
                row()
                    .w_full()
                    .h(DOCK_HEIGHT)
                    .center_y()
                    .child(col().grow(1.0).min_w(0.0).h_full().scroll_x().child(list))
                    .children(tabs.map(|tabs| tabs.tile(k, format!("{key}-tabs"))))
                    .child(line),
            ),
        )
    }
}

impl ToolDockItem {
    fn tile(&self, k: &Kit, active: bool, bottom: bool) -> El {
        let ink = if active { k.c.text_accent } else { k.c.text_base };
        let badge_ink = if k.forced.is_some() { k.c.text_base } else { k.c.info.fg };
        let (badge, description) = match self.badge {
            None => (None, String::new()),
            Some(ToolDockBadge::Dot) => {
                (Some(el().size(6.0, 6.0).radius(k.radius.sm).fill(badge_ink)), labels::label(Label::NeedsAttention))
            }
            Some(ToolDockBadge::Count(n)) => {
                let count = n.to_string();
                (Some(text(count.clone()).font(k.ty.small_medium).color(badge_ink)), count)
            }
        };
        let tile = col()
            .min_w(TARGET_SIZE)
            .h(TARGET_SIZE)
            .center()
            .px(4.0)
            .gap(2.0)
            .role("button")
            .label(self.label.clone())
            .description(description)
            .checked(active)
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .child(
                row()
                    .center()
                    .gap(4.0)
                    .w_full()
                    .children(self.glyph.map(|glyph| icon(glyph, 18.0).color(ink).a11y_hidden()))
                    .children(badge.map(El::a11y_hidden)),
            )
            .child(
                text(self.label.clone())
                    .w_full()
                    .align(Align::Center)
                    .truncate()
                    .font(k.ty.small_medium)
                    .color(ink)
                    .a11y_hidden(),
            )
            .children(active.then(|| {
                el().h(2.0)
                    .fill(k.c.text_accent)
                    .pin(Some(6.0), bottom.then_some(0.0), Some(6.0), (!bottom).then_some(0.0))
                    .a11y_hidden()
            }));
        k.focus_ring(k.interactive(tile), 2.0, -2.0)
    }
}

impl<S: 'static> Tabs<S> {
    fn tile(self, k: &Kit, key: String) -> El {
        let count = self.count;
        let tile = row()
            .key(key)
            .min_w(TARGET_SIZE)
            .min_h(TARGET_SIZE)
            .px(4.0)
            .center()
            .role("button")
            .label(self.label)
            .description(count.to_string())
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .child(
                text(format!("[{count}]"))
                    .px(6.0)
                    .py(2.0)
                    .font(k.ty.small_medium)
                    .color(k.c.text_base)
                    .fill(k.c.layer_03)
                    .radius(k.radius.md)
                    .a11y_hidden(),
            )
            .on_press_tx(self.open);
        k.focus_ring(k.interactive(tile), 2.0, -2.0)
    }
}

fn insertion_marker(k: &Kit, after: bool, key: String) -> El {
    let line = el().key(key).size(2.0, 36.0).fill(k.c.border_focus);
    let overlay = row().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).center_y().a11y_hidden();
    if after { overlay.justify_end().child(line) } else { overlay.child(line) }
}

impl<S: 'static> Dispatch<S> {
    fn bind(self: &Rc<Self>, tile: El, index: usize, count: usize, move_labels: [&str; 2]) -> El {
        let press = Rc::clone(self);
        let drag = Rc::clone(self);
        let keyboard = Rc::clone(self);
        let mut tile = tile
            .on_press_tx(move |s, tx| {
                // Pointer releases go through the machine; preserve normal button activation for
                // keyboard and accessibility without replaying clicks after a stationary hold.
                if tx.press_point().is_none() {
                    (press.handle)(s, ToolDockEvent::Select(index), tx);
                } else {
                    tx.live_only();
                }
            })
            .on_drag(move |s, d, tx| drag.drag(s, d, tx, index, count))
            .touch_drags_at_once()
            .on_key(move |s, ev, tx| {
                if !ev.mods.alt || ev.mods.ctrl || ev.mods.cmd || ev.mods.shift {
                    return false;
                }
                let to = match ev.key {
                    Key::Left => index.checked_sub(1),
                    Key::Right if index + 1 < count => Some(index + 1),
                    _ => None,
                };
                if let Some(to) = to {
                    keyboard.reorder(s, index, to, tx);
                    true
                } else {
                    false
                }
            });
        for (to, action, label) in [
            (index.checked_sub(1), "move-earlier", move_labels[0]),
            ((index + 1 < count).then_some(index + 1), "move-later", move_labels[1]),
        ] {
            if let Some(to) = to {
                let dock = Rc::clone(self);
                tile = tile.a11y_action(action, label, move |s, tx| dock.reorder(s, index, to, tx));
            }
        }
        tile
    }

    fn reorder(&self, s: &mut S, from: usize, to: usize, tx: &mut Tx) {
        let state = (self.access)(s);
        if state.pointer_id().is_some() {
            state.cancel();
            tx.cancel_pointer();
        }
        (self.handle)(s, ToolDockEvent::Move { from, to }, tx);
    }

    fn drag(&self, s: &mut S, d: &Drag, tx: &mut Tx, index: usize, count: usize) {
        let state = (self.access)(s);
        let before = state.preview();
        let [x, _] = d.window_point();
        let event = if d.phase == Phase::Down {
            Event::PointerDown { index, origin_x: x, now_sec: tx.clock() }
        } else if let Some(id) = state.pointer_id() {
            if d.cancelled() {
                Event::PointerCancel(id)
            } else {
                state.poll(tx.clock());
                let travel = d.dx.hypot(d.dy);
                let target = insertion_target(d, index, count);
                if d.phase == Phase::Move {
                    Event::PointerMove { id, x, travel, target }
                } else {
                    let inside = (0.0..=d.w).contains(&d.x) && (0.0..=d.h).contains(&d.y);
                    Event::PointerUp { id, travel, target, inside }
                }
            }
        } else {
            tx.live_only();
            return;
        };
        let effects = state.step(event);
        let mut visible = state.preview() != before;
        for effect in effects {
            match effect {
                Effect::WakeAt(due) => tx.wake_at(due),
                Effect::Select(index) => {
                    visible = true;
                    (self.handle)(s, ToolDockEvent::Select(index), tx);
                }
                Effect::Move { from, to } => {
                    visible = true;
                    (self.handle)(s, ToolDockEvent::Move { from, to }, tx);
                }
            }
        }
        if !visible {
            tx.live_only();
        }
    }
}

fn insertion_target(d: &Drag, index: usize, count: usize) -> usize {
    if d.w <= 0.0 {
        return index;
    }
    let fraction = if d.direction() == Direction::Rtl { 1.0 - d.x / d.w } else { d.x / d.w };
    let gap = (index as f32 + fraction + 0.5).floor() as usize;
    (gap - usize::from(gap > index)).min(count - 1)
}
