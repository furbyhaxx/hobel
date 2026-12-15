use std::rc::Rc;

use hobel::{Drag, El, Key, KeyEvent, Phase, Picked, Tx, col, el, icon, row, text};

use super::view::WorkspaceAccess;
use super::{
    DockWorkspaceState, MaximiseTarget, StripeDragEvent, StripeDragState, StripeSlot, ToolStripeItem, ToolStripeModel,
    ToolWindowId,
};
use crate::{ButtonSkin, ButtonVariant, Kit, State};

const ITEM_HEIGHT: f32 = 44.0;
const DRAG_SLOP: f32 = 4.0;

pub(super) fn rail<'a, S: 'static>(
    k: &Kit,
    workspace: &str,
    state: &DockWorkspaceState,
    access: &WorkspaceAccess<S>,
    tool: &dyn Fn(ToolWindowId) -> ToolStripeItem<'a>,
    slots: [StripeSlot; 2],
) -> El {
    let stripes = state.model().stripes();
    let mut rail = col().w(stripes.stripe_width()).h_full().min_h(0.0).fill(k.c.bg_deep);
    for (side_index, slot) in slots.into_iter().enumerate() {
        let tools = stripes.tools(slot);
        let open = stripes.open_tool(slot.region());
        let mut group = col().key(group_key(workspace, slot)).grow(1.0).w_full().min_h(0.0).clip_soft(0.0);
        if side_index == 1 {
            group = group.justify_end();
        }
        let landing = match state.stripe_drag {
            StripeDragState::Dragging { tool, target: Some((target_slot, index)) } if target_slot == slot => {
                Some((tool, index))
            }
            _ => None,
        };
        let mut final_index = 0;
        let final_len = tools.len() - usize::from(landing.is_some_and(|(held, _)| tools.contains(&held)));
        for (raw_index, &id) in tools.iter().enumerate() {
            let mut icon = item(k, workspace, access, id, tool(id), stripes.stripe_labels, open == Some(id));
            if let Some((held, at)) = landing {
                if held != id && at == final_index {
                    icon = icon.border_sides([2.0, 0.0, 0.0, 0.0], k.c.border_focus);
                } else if raw_index + 1 == tools.len() && at == final_len {
                    icon = icon.border_sides([0.0, 0.0, 2.0, 0.0], k.c.border_focus);
                }
                final_index += usize::from(held != id);
            }
            group = group.child(icon);
        }
        if tools.is_empty() && landing.is_some() {
            let [top, bottom] = if side_index == 0 { [Some(0.0), None] } else { [None, Some(0.0)] };
            group = group.child(el().pin(Some(0.0), top, Some(0.0), bottom).h(2.0).fill(k.c.border_focus).inert());
        }
        rail = rail.child(group);
    }
    rail
}

fn item<S: 'static>(
    k: &Kit,
    workspace: &str,
    access: &WorkspaceAccess<S>,
    id: ToolWindowId,
    item: ToolStripeItem<'_>,
    labels: bool,
    open: bool,
) -> El {
    let skin = ButtonSkin::for_variant(k, if open { ButtonVariant::Outline } else { ButtonVariant::Ghost });
    let mut body =
        row().w_full().h(ITEM_HEIGHT).center().gap(4.0).px(4.0).child(icon(item.icon, 16.0).color(skin.icon));
    if labels {
        body = body.child(text(item.title.clone()).font(k.ty.ui_compact).color(skin.ink).min_w(0.0).truncate());
    }
    let toggle = Rc::clone(access);
    let drag = Rc::clone(access);
    let keyboard = Rc::clone(access);
    let scope = workspace.to_owned();
    let key = format!("{workspace}-stripe-item-{}", id.0);
    let focus = key.clone();
    skin.paint(k, body, State::Rest, true)
        .role("button")
        .label(item.title.into_owned())
        .expanded(open)
        .key(key)
        .on_press_tx(move |s: &mut S, tx| {
            let model = toggle(s).model_mut();
            if model.stripes_mut().toggle(id) {
                model.focus_pane(MaximiseTarget::Tool(id));
            } else {
                tx.live_only();
            }
        })
        .on_key(move |s: &mut S, event: &KeyEvent, tx| {
            if !event.mods.alt || event.mods.ctrl || event.mods.cmd || event.mods.logo || event.mods.shift {
                return false;
            }
            if move_by_key(keyboard(s).model_mut().stripes_mut(), id, &event.key) {
                tx.instant();
                tx.focus(focus.clone(), true);
                true
            } else {
                false
            }
        })
        .on_drag(move |s: &mut S, event: &mut Drag, tx| stripe_drag(&drag, s, &scope, id, event, tx))
}

fn move_by_key(stripes: &mut ToolStripeModel, tool: ToolWindowId, key: &Key) -> bool {
    let Some(slot) = stripes.slot_of(tool) else { return false };
    let Some(index) = stripes.tools(slot).iter().position(|&other| other == tool) else { return false };
    let (destination, index) = match (slot, key) {
        (StripeSlot::LeftTop, Key::Right) => (StripeSlot::RightTop, index),
        (StripeSlot::LeftBottom, Key::Right) => (StripeSlot::RightBottom, index),
        (StripeSlot::RightTop, Key::Left) => (StripeSlot::LeftTop, index),
        (StripeSlot::RightBottom, Key::Left) => (StripeSlot::LeftBottom, index),
        (StripeSlot::LeftTop, Key::Down) if index + 1 == stripes.tools(slot).len() => (StripeSlot::LeftBottom, 0),
        (StripeSlot::RightTop, Key::Down) if index + 1 == stripes.tools(slot).len() => (StripeSlot::RightBottom, 0),
        (StripeSlot::LeftBottom, Key::Up) if index == 0 => {
            (StripeSlot::LeftTop, stripes.tools(StripeSlot::LeftTop).len())
        }
        (StripeSlot::RightBottom, Key::Up) if index == 0 => {
            (StripeSlot::RightTop, stripes.tools(StripeSlot::RightTop).len())
        }
        (_, Key::Up) => (slot, index.saturating_sub(1)),
        (_, Key::Down) => (slot, index + 1),
        _ => return false,
    };
    stripes.move_tool(tool, destination, index)
}

fn step(state: &mut DockWorkspaceState, event: StripeDragEvent) -> bool {
    let mut drag = std::mem::take(&mut state.stripe_drag);
    let changed = drag.step(state.model_mut().stripes_mut(), event);
    state.stripe_drag = drag;
    changed
}

fn stripe_drag<S: 'static>(
    access: &WorkspaceAccess<S>,
    s: &mut S,
    scope: &str,
    tool: ToolWindowId,
    event: &Drag,
    tx: &mut Tx,
) {
    let state = access(s);
    match event.phase {
        Phase::Down => {
            if !step(state, StripeDragEvent::Cancel) {
                tx.live_only();
            }
            return;
        }
        Phase::Move if matches!(state.stripe_drag, StripeDragState::Idle) => {
            if event.dx.abs().max(event.dy.abs()) < DRAG_SLOP || !step(state, StripeDragEvent::Start(tool)) {
                tx.live_only();
                return;
            }
        }
        Phase::Up if event.cancelled() => {
            if !step(state, StripeDragEvent::Cancel) {
                tx.live_only();
            }
            return;
        }
        Phase::Move | Phase::Up => {}
    }
    if !matches!(state.stripe_drag, StripeDragState::Dragging { tool: held, .. } if held == tool) {
        tx.live_only();
        return;
    }
    let access = Rc::clone(access);
    let scope = scope.to_owned();
    let [x, y] = event.window_point();
    let drop = event.phase == Phase::Up;
    tx.elements_at_in(scope.clone(), x, y, move |s: &mut S, picked, tx| {
        let state = access(s);
        let target = hit_group(&picked, &scope, state.model().stripes(), tool, y);
        let moved = step(state, StripeDragEvent::Hover(target));
        let finished = drop && step(state, StripeDragEvent::Drop);
        if moved || finished {
            tx.instant();
        } else {
            tx.live_only();
        }
    });
}

fn group_key(workspace: &str, slot: StripeSlot) -> String {
    format!("{workspace}-stripe-group-{}", slot.region().index())
}

fn hit_group(
    picked: &[Picked],
    workspace: &str,
    stripes: &ToolStripeModel,
    dragged: ToolWindowId,
    y: f32,
) -> Option<(StripeSlot, usize)> {
    let slot = StripeSlot::ALL.into_iter().find(|&slot| {
        let key = group_key(workspace, slot);
        picked.iter().any(|node| node.key() == Some(&key))
    })?;
    let item_prefix = format!("{workspace}-stripe-item-");
    let (hovered, after) = picked
        .iter()
        .find_map(|node| {
            let id = ToolWindowId(node.key()?.strip_prefix(&item_prefix)?.parse().ok()?);
            let [_, top, _, height] = node.rect();
            Some((id, y >= top + height * 0.5))
        })
        .unwrap_or((dragged, false));
    let tools = stripes.tools(slot);
    let index = if let Some(index) = tools.iter().position(|&id| id == hovered) {
        index + usize::from(after)
    } else if matches!(slot, StripeSlot::LeftTop | StripeSlot::RightTop) {
        tools.len()
    } else {
        0
    };
    let removed_before = tools.get(..index)?.contains(&dragged);
    Some((slot, index - usize::from(removed_before)))
}
