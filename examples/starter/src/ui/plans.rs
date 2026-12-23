use hobel::{col, row, text, El};
use hobel_icons as icons;
use hobel_kit::{
    Adaptive, Button, Checkbox, Chip, ChipVariant, EmptyState, IconButton, Kit, ListDetail, ListGroup, ListTile,
    Screen, TextInput,
};

use crate::app::State;
use crate::model::{Area, Plan};
use crate::theme::{area_color, area_icon};

pub fn screen(s: &State, k: &Kit, a: &Adaptive) -> El {
    let open = s.open_plan.and_then(|id| s.data.plan(id));
    let split = ListDetail::splits(a);
    ListDetail::new(open.is_some(), |a| list(s, k, a, split), |a| open.map_or_else(hobel::el, |p| detail(p, k, a, split)))
        .placeholder(
            EmptyState::new("Pick a plan").description("Its note and actions show up here.").icon(&icons::LIST_TODO),
        )
        .build(k, a)
}

fn list(s: &State, k: &Kit, a: &Adaptive, split: bool) -> El {
    let search = TextInput::new(&s.search)
        .label("Search plans")
        .placeholder("Search")
        .leading_icon(&icons::SEARCH)
        .clear_button()
        .on_edit(|s: &mut State| &mut s.search)
        .build(k);
    let chip = |label: &str, area: Option<Area>| {
        Chip::new(label)
            .variant(ChipVariant::Filter)
            .selected(s.area == area)
            .on_press(move |s: &mut State| s.area = area)
            .build(k)
    };
    let areas = Area::ALL.into_iter().map(|area| chip(area.label(), Some(area)));
    let chips = row().w_full().scroll_x().child(row().gap(8.0).child(chip("All", None)).children(areas));
    let toolbar = col().w_full().gap(12.0).child(search).child(chips);

    let plans = s.data.filtered(&s.search.text, s.area);
    let content = if s.data.plans.is_empty() {
        EmptyState::new("No plans yet")
            .description("Write down the first thing you want to get done.")
            .icon(&icons::LIST_TODO)
            .action("New plan", State::start_plan)
            .build(k)
    } else if plans.is_empty() {
        EmptyState::new("Nothing matches").description("Try another word or area.").icon(&icons::SEARCH).build(k)
    } else {
        let selected = s.open_plan.filter(|_| split);
        ListGroup::new()
            .rows(plans.into_iter().map(|p| {
                let row = plan_row(p, k);
                if selected == Some(p.id) { row.fill(k.c.pressed) } else { row }
            }))
            .build(k)
    };
    Screen::new("plans", "Plans").toolbar(toolbar).child(content).build(k, a)
}

fn detail(p: &Plan, k: &Kit, a: &Adaptive, split: bool) -> El {
    let id = p.id;
    let color = area_color(k, p.area);
    let header = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(k.icon_badge_in(area_icon(p.area), color))
        .child(
            col()
                .grow(1.0)
                .child(text(p.area.label()).font(k.ty.body_medium).color(k.c.text_base))
                .child(text(if p.done { "Done" } else { "Open" }).font(k.ty.ui).color(k.c.text_muted)),
        );
    let note = if p.note.is_empty() { "No note" } else { p.note.as_str() };
    let ink = if p.note.is_empty() { k.c.text_muted } else { k.c.text_base };
    let card = k.panel().gap(16.0).child(header).child(text(note).font(k.ty.body).color(ink).w_full().wrap().selectable(true));
    let toggle = if p.done { Button::new("Reopen") } else { Button::new("Mark as done").primary().icon(&icons::CHECK) };
    let toggle = toggle.on_press(move |s: &mut State| s.toggle_done(id)).build(k);

    let delete = IconButton::quiet(&icons::TRASH_2, "Delete plan")
        .on_press_tx(move |s: &mut State, tx| s.delete_plan(id, tx))
        .build(k);
    let screen = Screen::new(format!("plan-{id}"), p.title.clone()).narrow().action(delete);
    let screen = if split { screen } else { screen.on_back("Plans", |s: &mut State| s.open_plan = None) };
    screen.child(card).child(row().child(toggle)).build(k, a)
}

/// One plan in any list: tick it off on the left, open it with the rest.
pub fn plan_row(p: &Plan, k: &Kit) -> El {
    let id = p.id;
    let check = Checkbox::new(p.done)
        .label(format!("{} done", p.title))
        .hide_label()
        .on_toggle(move |s: &mut State| s.toggle_done(id))
        .build(k);
    let tile = ListTile::new(p.title.clone())
        .subtitle(p.area.label())
        .leading(k.icon_badge_in(area_icon(p.area), area_color(k, p.area)))
        .trailing(check)
        .on_press(move |s: &mut State| s.show_plan(id))
        .build(k);
    tile.key(format!("plan-row-{id}")).opacity(if p.done { 0.6 } else { 1.0 })
}
