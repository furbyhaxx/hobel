use crate::shell::Access;
use crate::{IslandsShell, IslandsTheme};
use hobel::{Drag, El, Phase, Picked, Tx, col, el, icon, text};
use hobel_kit::shell::{
    MaximiseTarget, StripeDragEvent, StripeDragState, StripeSlot, ToolStripeItem, ToolStripeModel, ToolWindowId,
};

/// The two groups on one edge of the workbench.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolStripe {
    /// LeftTop and LeftBottom.
    Left,
    /// RightTop and RightBottom.
    Right,
}
impl ToolStripe {
    /// Builds both drop groups, including empty targets.
    pub fn build<'a, S: 'static>(
        self,
        shell: &IslandsShell<'_, S>,
        theme: IslandsTheme,
        tool: impl Fn(ToolWindowId) -> ToolStripeItem<'a>,
    ) -> El {
        let stripes = shell.state.model.stripes();
        let m = theme.metrics();
        let t = theme.tokens();
        let key = &shell.key;
        let side = if self == Self::Left { "left" } else { "right" };
        let mut rail = col()
            .key(format!("{key}-{side}"))
            .role("toolbar")
            .label(format!("{side} tools"))
            .w(m.stripe_width)
            .min_w(m.stripe_width)
            .h_full();
        let slots = if self == Self::Left {
            &StripeSlot::ALL[..2]
        } else {
            &StripeSlot::ALL[2..]
        };
        for (index, &slot) in slots.iter().enumerate() {
            let tools = stripes.tools(slot);
            let bottom = index == 1;
            let mut group = col()
                .key(format!("{key}-{slot:?}"))
                .grow(1.)
                .min_h(0.)
                .w_full()
                .scroll(Default::default());
            if bottom {
                group = group.child(el().grow(1.));
            }
            let landing = match shell.state.stripe {
                StripeDragState::Dragging {
                    tool,
                    target: Some((dest, at)),
                } if dest == slot => Some((tool, at)),
                _ => None,
            };
            let mut position = 0;
            let mut shown = false;
            for &id in tools {
                let item = tool(id);
                let open = stripes.open_tool(slot.region()) == Some(id);
                let ink = if open { t.selection_ink } else { t.text_primary };
                let mut tile = theme.tile(icon(item.icon, m.icon_size).color(ink));
                if open {
                    tile = tile.fill(t.selection).hover_fill(t.selection);
                }
                let toggle = shell.access.clone();
                let drag = shell.access.clone();
                let scope = key.clone();
                let mut button = col()
                    .center()
                    .w_full()
                    .min_h(m.tile_size)
                    .role("button")
                    .focusable(true)
                    .label(item.title.to_string())
                    .help(item.title.to_string())
                    .key(format!("{key}-stripe-item-{}", id.0))
                    .expanded(open)
                    .child(tile)
                    .on_press(move |s: &mut S| {
                        let model = &mut toggle(s).model;
                        model.stripes_mut().toggle(id);
                        model.focus_pane(MaximiseTarget::Tool(id));
                    })
                    .on_drag(move |s: &mut S, event: &mut Drag, tx| drag_tool(&drag, &scope, s, id, event, tx));
                if theme.stripe_labels {
                    button = button.child(
                        text(item.title.into_owned())
                            .font(theme.ui(11.))
                            .color(t.text_primary)
                            .wrap_anywhere()
                            .max_w(m.stripe_width - 4.),
                    );
                }
                let edge = if self == Self::Left {
                    (Some(0.), None)
                } else {
                    (None, Some(0.))
                };
                button = button.child(
                    el().pin(edge.0, Some(8.), edge.1, Some(8.))
                        .w(if open { 3. } else { 1. })
                        .fill(if open { t.border_focus } else { t.border_active })
                        .inert(),
                );
                if let Some((held, at)) = landing
                    && held != id
                {
                    if at == position {
                        button = button.child(marker(theme));
                        shown = true;
                    }
                    position += 1;
                }
                group = group.child(button);
            }
            if landing.is_some() && !shown {
                let offset = if tools.is_empty() && !bottom { 0. } else { -2. };
                group = group.child(el().w_full().h(0.).child(marker(theme).offset(0., offset)));
            }
            rail = rail.child(group);
        }
        rail
    }
}
fn marker(theme: IslandsTheme) -> El {
    el().absolute(0., 0.)
        .w_full()
        .h(2.)
        .fill(theme.tokens().border_focus)
        .inert()
}
fn drag_tool<S: 'static>(access: &Access<S>, key: &str, s: &mut S, id: ToolWindowId, event: &Drag, tx: &mut Tx) {
    let state = access(s);
    if event.phase == Phase::Down || event.cancelled() {
        state.stripe = StripeDragState::Idle;
        return;
    }
    if state.stripe == StripeDragState::Idle
        && (event.phase != Phase::Move
            || event.dx.abs().max(event.dy.abs()) < 4.
            || !state.stripe.step(state.model.stripes_mut(), StripeDragEvent::Start(id)))
    {
        tx.live_only();
        return;
    }
    let access = access.clone();
    let scope = key.to_owned();
    let [x, y] = event.window_point();
    let finish = event.phase == Phase::Up;
    tx.elements_at_in(key.to_owned(), x, y, move |s: &mut S, hits, tx| {
        let state = access(s);
        let stripes = state.model.stripes_mut();
        let to = landing(&scope, &hits, stripes, id, y);
        let changed = state.stripe.step(stripes, StripeDragEvent::Hover(to));
        if finish {
            state.stripe.step(stripes, StripeDragEvent::Drop);
        } else if !changed {
            tx.live_only();
            return;
        }
        tx.instant();
    });
}
fn landing(
    scope: &str,
    hits: &[Picked],
    model: &ToolStripeModel,
    held: ToolWindowId,
    y: f32,
) -> Option<(StripeSlot, usize)> {
    let slot = StripeSlot::ALL.into_iter().find(|slot| {
        let name = format!("{scope}-{slot:?}");
        hits.iter().any(|node| node.key() == Some(&name))
    })?;
    let items = model.tools(slot);
    let prefix = format!("{scope}-stripe-item-");
    let raw = hits
        .iter()
        .find_map(|node| {
            let id = ToolWindowId(node.key()?.strip_prefix(&prefix)?.parse().ok()?);
            let [_, top, _, h] = node.rect();
            Some(items.iter().position(|other| *other == id)? + usize::from(y >= top + h * 0.5))
        })
        .unwrap_or(if matches!(slot, StripeSlot::LeftTop | StripeSlot::RightTop) {
            items.len()
        } else {
            0
        });
    Some((slot, raw - usize::from(items[..raw].contains(&held))))
}
