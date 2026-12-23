use hobel::Cx;
use hobel_kit::{Button, Field, Kit, Modal, SegmentedControl, TextArea, TextInput};

use crate::app::{Sheet, State};
use crate::model::Area;

/// Mounts whatever is open over the screens. A `Modal` is a dialog on wide windows and a bottom
/// sheet on phones.
pub fn mount(s: &State, k: &Kit, cx: &mut Cx<State>) {
    let title = TextInput::new(&s.draft_title)
        .label("Title")
        .placeholder("What do you want to get done?")
        .on_edit(|s: &mut State| &mut s.draft_title)
        .on_submit(|s: &mut State, tx| s.add_plan(tx))
        .build(k);
    let note = TextArea::new(&s.draft_note)
        .label("Note")
        .placeholder("Anything worth remembering")
        .rows(3)
        .on_edit(|s: &mut State| &mut s.draft_note)
        .build(k);
    let area = SegmentedControl::new(&Area::ALL.map(Area::label), Area::ALL.iter().position(|a| *a == s.draft_area))
        .label("Area")
        .on_pick(|s: &mut State, i, _| s.draft_area = Area::ALL[i])
        .build(k);
    Modal::new("new-plan", "New plan")
        .open(s.sheet == Sheet::NewPlan)
        .on_close(|s: &mut State| s.sheet = Sheet::None)
        .child(Field::new().label("Title").control(title).build(k))
        .child(Field::new().label("Note").control(note).build(k))
        .child(Field::new().label("Area").control(area).build(k))
        .secondary(Button::new("Cancel").on_press(|s: &mut State| s.sheet = Sheet::None))
        .primary_tx("Add plan", s.can_add(), |s: &mut State, tx| s.add_plan(tx))
        .mount(k, cx);

    Modal::new("reset", "Delete all plans?")
        .description("This removes every plan from this device. It cannot be undone.")
        .open(s.sheet == Sheet::ConfirmReset)
        .on_close(|s: &mut State| s.sheet = Sheet::None)
        .secondary(Button::new("Keep them").on_press(|s: &mut State| s.sheet = Sheet::None))
        .primary_tx("Delete all", true, |s: &mut State, tx| s.reset(tx))
        .mount(k, cx);
}
