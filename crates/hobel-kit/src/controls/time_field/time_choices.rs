//! Discrete time choices and a draft shared by time picker skins.

use std::rc::Rc;

use hobel::machine::Effects;
use hobel::{El, Key, KeyEvent, Tx, col, row, text};

use super::machine::{TimeSegment, step_segment, time_segments};
use super::{HourCycle, TimeFieldState, TimeValue};
use crate::Kit;

#[derive(Clone, Copy, Debug, Default)]
enum Draft {
    #[default]
    Closed,
    Open {
        value: TimeValue,
        options: TimePickerOptions,
    },
}

/// State for a segmented time field and its transactional picker.
#[derive(Clone, Debug, Default)]
pub struct TimePickerState {
    field: TimeFieldState,
    draft: Draft,
}

/// Transitions that can change the picker draft or apply it to the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimePickerEvent {
    Open(TimePickerOptions),
    Choose(TimeValue),
    Apply,
    Cancel,
}

/// Emitted when Apply changes the accepted field value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimePickerEffect {
    Changed(TimeValue),
}

impl TimePickerState {
    pub fn new(value: Option<TimeValue>) -> Self {
        Self { field: TimeFieldState::new(value), draft: Draft::Closed }
    }

    pub fn value(&self) -> Option<TimeValue> {
        self.field.value()
    }

    pub fn set_value(&mut self, value: Option<TimeValue>) {
        self.field.set_value(value);
        self.draft = Draft::Closed;
    }

    pub fn field(&self) -> &TimeFieldState {
        &self.field
    }

    pub fn field_mut(&mut self) -> &mut TimeFieldState {
        &mut self.field
    }

    pub fn draft(&self) -> Option<TimeValue> {
        match self.draft {
            Draft::Closed => None,
            Draft::Open { value, .. } => Some(value),
        }
    }

    pub fn step(&mut self, event: TimePickerEvent) -> Effects<TimePickerEffect> {
        match (self.draft, event) {
            (Draft::Closed, TimePickerEvent::Open(options)) => {
                let value = self.field.value().unwrap_or(TimeValue::MIDNIGHT);
                self.draft = Draft::Open { value: options.align(value), options };
            }
            (Draft::Open { options, .. }, TimePickerEvent::Choose(value)) => {
                self.draft = Draft::Open { value: options.align(value), options };
            }
            (Draft::Open { value, .. }, TimePickerEvent::Apply) => {
                let changed = self.value() != Some(value);
                self.set_value(Some(value));
                if changed {
                    return Effects::one(TimePickerEffect::Changed(value));
                }
            }
            (_, TimePickerEvent::Cancel) => self.draft = Draft::Closed,
            _ => {}
        }
        Effects::none()
    }
}

/// Settings and segment choices shared by the picker face and segmented entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimePickerOptions {
    cycle: HourCycle,
    minute_step: u8,
}

impl TimePickerOptions {
    pub fn new(cycle: HourCycle, minute_step: u8) -> Self {
        Self { cycle, minute_step: minute_step.clamp(1, 59) }
    }

    pub fn hour_cycle(self) -> HourCycle {
        self.cycle
    }

    pub fn minute_step(self) -> u8 {
        self.minute_step
    }

    /// The initial tab stop on the picker face.
    pub fn first_key(prefix: &str) -> String {
        format!("{prefix}-hour")
    }

    fn align(self, value: TimeValue) -> TimeValue {
        let minute = (value.minute() / self.minute_step) * self.minute_step;
        TimeValue::hm(value.hour(), minute).unwrap_or(TimeValue::MIDNIGHT)
    }

    /// Builds the selection columns for an open draft.
    pub fn build<S: 'static>(
        self,
        prefix: &str,
        draft: TimeValue,
        kit: &Kit,
        lens: impl for<'a> Fn(&'a mut S) -> &'a mut TimePickerState + 'static,
    ) -> El {
        let lens: Rc<PickerLens<S>> = Rc::new(lens);
        time_segments(self.cycle, false).iter().fold(row().w_full().gap(6.0).role("group"), |face, &segment| {
            let choice = Choice { options: self, segment };
            face.child(choice.build(prefix, draft, kit, Rc::clone(&lens)))
        })
    }
}

type PickerLens<S> = dyn for<'a> Fn(&'a mut S) -> &'a mut TimePickerState;

#[derive(Clone, Copy)]
struct Choice {
    options: TimePickerOptions,
    segment: TimeSegment,
}

impl Choice {
    fn range(self) -> (i32, i32, i32) {
        match self.segment {
            TimeSegment::Hour if self.options.cycle == HourCycle::H12 => (1, 12, 1),
            TimeSegment::Hour => (0, 23, 1),
            TimeSegment::Minute => {
                let step = i32::from(self.options.minute_step);
                (0, (59 / step) * step, step)
            }
            TimeSegment::Period => (0, 1, 1),
            TimeSegment::Second => (0, 59, 1),
        }
    }

    fn index(self, value: TimeValue) -> i32 {
        match self.segment {
            TimeSegment::Hour if self.options.cycle == HourCycle::H12 => i32::from(value.hour12().0),
            TimeSegment::Hour => i32::from(value.hour()),
            TimeSegment::Minute => i32::from(value.minute()),
            TimeSegment::Period => i32::from(value.is_pm()),
            TimeSegment::Second => i32::from(value.second()),
        }
    }

    fn with_index(self, value: TimeValue, index: i32) -> TimeValue {
        let index = index as u8;
        match self.segment {
            TimeSegment::Hour if self.options.cycle == HourCycle::H12 => value.with_hour12(index, value.is_pm()),
            TimeSegment::Hour => value.with_hour(index),
            TimeSegment::Minute => value.with_minute(index),
            TimeSegment::Period => Some(value.with_pm(index != 0)),
            TimeSegment::Second => value.with_second(index),
        }
        .unwrap_or(value)
    }

    fn display(self, index: i32) -> String {
        match self.segment {
            TimeSegment::Period => if index == 0 { "AM" } else { "PM" }.to_owned(),
            TimeSegment::Hour if self.options.cycle == HourCycle::H12 => index.to_string(),
            _ => format!("{index:02}"),
        }
    }

    fn neighbor(self, index: i32, delta: i32) -> i32 {
        let (min, max, step) = self.range();
        step_segment(index, delta, min, max, step, self.segment != TimeSegment::Period)
    }

    fn select<S>(self, state: &mut S, lens: &PickerLens<S>, target: impl FnOnce(i32) -> i32) {
        let state = lens(state);
        if let Some(draft) = state.draft() {
            let next = self.with_index(draft, target(self.index(draft)));
            state.step(TimePickerEvent::Choose(next));
        }
    }

    fn build<S: 'static>(self, prefix: &str, draft: TimeValue, kit: &Kit, lens: Rc<PickerLens<S>>) -> El {
        let key = format!("{prefix}-{}", self.segment.key_suffix());
        let (min, max, step) = self.range();
        let index = self.index(draft);
        let label = self.segment.label();
        let captions = |value: String, color| text(value).font(kit.ty.ui).color(color).a11y_hidden();
        let neighbor = |delta, suffix| {
            let next = self.neighbor(index, delta);
            if next == index {
                return row().h(32.0).a11y_hidden();
            }
            let lens = Rc::clone(&lens);
            let focus = key.clone();
            kit.interactive(
                row()
                    .key(format!("{key}-{suffix}"))
                    .role("button")
                    .label(format!("{label}, {}", self.display(next)))
                    .w_full()
                    .h(32.0)
                    .center()
                    .radius(kit.radius.sm)
                    .tab_index(-1)
                    .cursor(hobel::Cursor::Pointer)
                    .child(captions(self.display(next), kit.c.text_muted))
                    .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                        self.select(s, &*lens, |current| self.neighbor(current, delta));
                        tx.focus(focus.clone(), false);
                    }),
            )
        };
        let key_lens = Rc::clone(&lens);
        let step_lens = Rc::clone(&lens);
        let set_lens = Rc::clone(&lens);
        let center_key = key.clone();
        let center = row()
            .key(key.clone())
            .role("spinbutton")
            .label(label)
            .a11y_value(self.display(index))
            .range_value(f64::from(index), f64::from(min), f64::from(max))
            .range_step(f64::from(step))
            .w_full()
            .h(36.0)
            .center()
            .radius(kit.radius.sm)
            .fill(kit.c.bg_contrast)
            .focusable(true)
            .child(captions(self.display(index), kit.c.text_contrast))
            .on_press_tx(move |_: &mut S, tx: &mut Tx| tx.focus(center_key.clone(), false))
            .on_step(move |s: &mut S, delta, _| {
                self.select(s, &*step_lens, |index| self.neighbor(index, delta.signum()));
            })
            .on_set_value(move |s: &mut S, value, _| {
                let n = (((value as i32).clamp(min, max) - min) / step) * step + min;
                self.select(s, &*set_lens, |_| n);
            })
            .on_key(move |s: &mut S, event: &KeyEvent, _| {
                if event.mods.cmd || event.mods.ctrl || event.mods.alt || event.mods.logo {
                    return false;
                }
                match event.key {
                    Key::Up => self.select(s, &*key_lens, |index| self.neighbor(index, -1)),
                    Key::Down => self.select(s, &*key_lens, |index| self.neighbor(index, 1)),
                    Key::Home => self.select(s, &*key_lens, |_| min),
                    Key::End => self.select(s, &*key_lens, |_| max),
                    _ => return false,
                }
                true
            });
        col()
            .min_w(48.0)
            .grow(1.0)
            .gap(2.0)
            .child(
                row()
                    .w_full()
                    .h(20.0)
                    .center()
                    .child(text(label).font(kit.ty.small).color(kit.c.text_muted).a11y_hidden()),
            )
            .child(neighbor(-1, "previous"))
            .child(kit.focus_ring(center, 2.0, 2.0))
            .child(neighbor(1, "next"))
    }
}
