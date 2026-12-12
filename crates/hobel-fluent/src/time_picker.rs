//! Fluent time entry with a draft picker using Kit time segments and choices.

use std::rc::Rc;

use hobel::{El, HasPopup, Tx, col, icon, row};
use hobel_kit::{
    HourCycle, Kit, TimeField, TimePickerEvent, TimePickerOptions, TimePickerState, headless,
};

use crate::{Button, ButtonAppearance, FluentTheme, popover};

/// Editable time segments with an anchored picker and explicit Apply and Cancel actions.
pub struct TimePicker<'a> {
    key: String,
    label: String,
    state: &'a TimePickerState,
    cycle: HourCycle,
    minute_step: u8,
}

impl<'a> TimePicker<'a> {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        state: &'a TimePickerState,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            state,
            cycle: HourCycle::H12,
            minute_step: 1,
        }
    }

    pub fn hour_cycle(mut self, cycle: HourCycle) -> Self {
        self.cycle = cycle;
        self
    }

    /// The minute increment used by the chooser and by arrow stepping in the field.
    pub fn minute_step(mut self, step: u8) -> Self {
        self.minute_step = step;
        self
    }

    pub fn build<S: 'static>(
        self,
        theme: &FluentTheme,
        kit: &Kit,
        layer: &mut Vec<El>,
        lens: impl for<'s> Fn(&'s mut S) -> &'s mut TimePickerState + 'static,
    ) -> El {
        let lens = Rc::new(lens);
        let field_lens = Rc::clone(&lens);
        let options = TimePickerOptions::new(self.cycle, self.minute_step);
        let field = TimeField::new(self.state.field())
            .key(self.key.clone())
            .label(self.label.clone())
            .hour_cycle(options.hour_cycle())
            .minute_step(options.minute_step())
            .width(Some(if self.cycle == HourCycle::H12 {
                120.0
            } else {
                90.0
            }))
            .leading_icon(false)
            .on_edit(move |s: &mut S| field_lens(s).field_mut())
            .build(kit);

        let anchor = format!("{}-picker-anchor", self.key);
        let trigger = format!("{}-open", self.key);
        let choices = format!("{}-choice", self.key);
        let popup = headless::Popover::new(format!("{}-picker", self.key));
        let first_choice = TimePickerOptions::first_key(&choices);
        let open_lens = Rc::clone(&lens);
        let draft = self.state.draft();
        let mut trigger_el = row()
            .key(trigger.clone())
            .size(32.0, 32.0)
            .center()
            .radius(4.0)
            .fill(theme.button_fill)
            .outline(1.0, -1.0, theme.stroke)
            .hover_fill(theme.hover)
            .press_fill(theme.pressed)
            .focus_ring(2.0, 1.0, theme.focus())
            .cursor(hobel::Cursor::Pointer)
            .has_popup(HasPopup::Dialog)
            .expanded(draft.is_some())
            .child(
                icon(&hobel_icons::CLOCK, 16.0)
                    .color(theme.text())
                    .a11y_hidden(),
            );
        if draft.is_some() {
            trigger_el = trigger_el.controls(popup.panel_key());
        }
        if theme.forced_colors() {
            trigger_el = trigger_el
                .hover_motion(hobel::Anim::INSTANT, hobel::Anim::INSTANT)
                .press_motion(hobel::Anim::INSTANT, hobel::Anim::INSTANT);
        }
        let opener = headless::Button::new(trigger_el)
            .label(format!("Choose {}", self.label.to_lowercase()))
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                open_lens(s).step(TimePickerEvent::Open(options));
                tx.focus(first_choice.clone(), true);
            })
            .build();
        if let Some(draft) = draft {
            let options_lens = Rc::clone(&lens);
            let face = options.build(&choices, draft, kit, move |s| options_lens(s));
            let close = move |s: &mut S, tx: &mut Tx, event| {
                lens(s).step(event);
                tx.focus(trigger.clone(), true);
            };
            let apply = close.clone();
            let cancel = close.clone();
            let actions = row()
                .w_full()
                .gap(8.0)
                .justify_end()
                .flex_wrap()
                .child(
                    Button::new(format!("{}-cancel", self.key), "Cancel")
                        .build(theme, move |s, tx| cancel(s, tx, TimePickerEvent::Cancel)),
                )
                .child(
                    Button::new(format!("{}-apply", self.key), "Apply")
                        .appearance(ButtonAppearance::Primary)
                        .build(theme, move |s, tx| apply(s, tx, TimePickerEvent::Apply)),
                );
            popup
                .label(self.label)
                .modal(true)
                .open(true)
                .focus_return(false)
                .on_close_tx(move |s, tx| close(s, tx, TimePickerEvent::Cancel))
                .content(popover::surface(
                    col().gap(10.0).child(face).child(actions),
                    230.0,
                    theme,
                    kit,
                ))
                .mount_at(&anchor, layer);
        }
        row()
            .key(anchor)
            .gap(4.0)
            .items_center()
            .child(field)
            .child(opener)
    }
}
