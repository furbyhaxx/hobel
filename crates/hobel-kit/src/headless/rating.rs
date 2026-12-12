//! Bounded rating input with pointer preview and a single keyboard and accessibility stop.

use std::rc::Rc;

use hobel::machine::Effects;
use hobel::{Cursor, Direction, El, Key, KeyEvent, Tx, el, row};

/// Smallest increment supported by the rating.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RatingPrecision {
    #[default]
    Whole,
    Half,
}

impl RatingPrecision {
    fn units(self) -> u16 {
        match self {
            Self::Whole => 1,
            Self::Half => 2,
        }
    }
}

/// Whether the rating accepts edits, just displays a value, or is temporarily unavailable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RatingMode {
    #[default]
    Editable,
    ReadOnly,
    Disabled,
}

/// How much of one rating mark to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RatingFill {
    Empty,
    Half,
    Full,
}

/// Visual state supplied to the mark renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RatingMark {
    pub fill: RatingFill,
    pub preview: bool,
    pub mode: RatingMode,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Presentation {
    #[default]
    Committed,
    Preview(u16),
}

#[derive(Clone, Copy)]
enum Event {
    Hover(u16),
    Leave(u16),
    Choose(u16),
    Step(i32),
    Set(u16),
    Limit(bool),
    Clear,
}

/// An optional committed score and its transient preview. Scores are stored as integer steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RatingState {
    maximum: u8,
    precision: RatingPrecision,
    current: u16,
    presentation: Presentation,
}

impl RatingState {
    /// A maximum of zero becomes one. Scores round to the nearest step within the range.
    /// Zero and non-finite inputs produce an unrated state.
    pub fn new(maximum: u8, precision: RatingPrecision, value: Option<f32>) -> Self {
        let mut state = Self { maximum: maximum.max(1), precision, current: 0, presentation: Presentation::Committed };
        state.set_value(value);
        state
    }

    pub fn maximum(self) -> u8 {
        self.maximum
    }

    pub fn value(self) -> Option<f32> {
        (self.current != 0).then(|| self.score(self.current))
    }

    pub fn preview(self) -> Option<f32> {
        match self.presentation {
            Presentation::Committed => None,
            Presentation::Preview(steps) => Some(self.score(steps)),
        }
    }

    pub fn set_value(&mut self, value: Option<f32>) {
        self.current = self.quantize(f64::from(value.unwrap_or(0.0)));
        self.clear_preview();
    }

    /// Clear an outstanding pointer preview when dismissing or replacing the containing view.
    pub fn clear_preview(&mut self) {
        self.presentation = Presentation::Committed;
    }

    fn limit(self) -> u16 {
        u16::from(self.maximum) * self.precision.units()
    }

    fn quantize(self, value: f64) -> u16 {
        if value.is_finite() {
            (value.clamp(0.0, f64::from(self.maximum)) * f64::from(self.precision.units())).round() as u16
        } else {
            0
        }
    }

    fn score(self, steps: u16) -> f32 {
        f32::from(steps) / f32::from(self.precision.units())
    }

    fn step(&mut self, event: Event, allow_clear: bool) -> Effects<Option<f32>> {
        let low = u16::from(!allow_clear);
        let next = match event {
            Event::Hover(value) => {
                self.presentation = Presentation::Preview(value);
                return Effects::none();
            }
            Event::Leave(value) => {
                if self.presentation == Presentation::Preview(value) {
                    self.clear_preview();
                }
                return Effects::none();
            }
            Event::Choose(value) if allow_clear && self.current == value => 0,
            Event::Choose(value) | Event::Set(value) => value,
            Event::Step(delta) => {
                i32::from(self.current).saturating_add(delta).clamp(i32::from(low), i32::from(self.limit())) as u16
            }
            Event::Limit(maximum) => {
                if maximum {
                    self.limit()
                } else {
                    low
                }
            }
            Event::Clear if allow_clear => 0,
            Event::Clear => return Effects::none(),
        }
        .clamp(low, self.limit());
        self.clear_preview();
        if next == self.current {
            return Effects::none();
        }
        self.current = next;
        Effects::one(self.value())
    }
}

type Lens<S> = dyn for<'s> Fn(&'s mut S) -> &'s mut RatingState;
type OnChange<S> = dyn Fn(&mut S, Option<f32>, &mut Tx);

struct Input<S> {
    lens: Rc<Lens<S>>,
    on_change: Rc<OnChange<S>>,
    allow_clear: bool,
}

impl<S> Input<S> {
    fn dispatch(&self, state: &mut S, tx: &mut Tx, event: Event) {
        for value in (self.lens)(state).step(event, self.allow_clear) {
            (self.on_change)(state, value, tx);
        }
    }
}

/// Shared rating layout, keyboard routing and accessibility. The caller supplies the mark paint.
pub struct Rating<'a> {
    key: String,
    label: String,
    value_text: Option<String>,
    state: &'a RatingState,
    mode: RatingMode,
    allow_clear: bool,
}

impl<'a> Rating<'a> {
    pub fn new(key: impl Into<String>, label: impl Into<String>, state: &'a RatingState) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            state,
            value_text: None,
            mode: RatingMode::Editable,
            allow_clear: false,
        }
    }

    pub fn mode(mut self, mode: RatingMode) -> Self {
        self.mode = mode;
        self
    }

    /// Allow returning to the unrated state by reselecting the score or pressing Delete.
    pub fn allow_clear(mut self, enabled: bool) -> Self {
        self.allow_clear = enabled;
        self
    }

    /// Override the spoken committed value, for example when localizing the control.
    pub fn value_text(mut self, value: impl Into<String>) -> Self {
        self.value_text = Some(value.into());
        self
    }

    /// Use the caller's container and mark renderer. The target decorator can add pointer
    /// feedback behind each mark while leaving hit areas and input behavior shared.
    pub fn build<S: 'static>(
        self,
        container: El,
        target_size: f32,
        render: impl Fn(RatingMark) -> El,
        decorate_target: impl Fn(El) -> El,
        lens: impl for<'s> Fn(&'s mut S) -> &'s mut RatingState + 'static,
        on_change: impl Fn(&mut S, Option<f32>, &mut Tx) + 'static,
    ) -> El {
        let editable = self.mode == RatingMode::Editable;
        let input = editable.then(|| {
            Rc::new(Input { lens: Rc::new(lens), on_change: Rc::new(on_change), allow_clear: self.allow_clear })
        });
        let mark_size = if target_size.is_finite() { target_size.max(1.0) } else { 32.0 };
        let units = self.state.precision.units();
        let (score, preview) = match self.state.presentation {
            Presentation::Preview(steps) if editable => (steps, true),
            _ => (self.state.current, false),
        };
        let mut control = container.key(self.key.clone()).flex_wrap();
        for mark in 0..u16::from(self.state.maximum) {
            let fill = match score.saturating_sub(mark * units) {
                0 => RatingFill::Empty,
                1 if units == 2 => RatingFill::Half,
                _ => RatingFill::Full,
            };
            let visual = render(RatingMark { fill, preview, mode: self.mode }).a11y_hidden();
            let mut item = row().key(format!("{}-star-{}", self.key, mark + 1)).size(mark_size, mark_size).center();
            if let Some(input) = &input {
                let mut hits = row().absolute(0.0, 0.0).size(mark_size, mark_size);
                for step in 1..=units {
                    let hit = input_target(
                        mark * units + step,
                        mark_size / f32::from(units),
                        mark_size,
                        &self.key,
                        Rc::clone(input),
                    );
                    hits = hits.child(decorate_target(hit));
                }
                item = item.child(hits);
            }
            control = control.child(item.child(visual).a11y_hidden());
        }
        let spoken = self.value_text.unwrap_or_else(|| {
            let max = self.state.maximum();
            self.state.value().map_or_else(|| format!("No rating, out of {max}"), |n| format!("{n} of {max}"))
        });
        if self.mode == RatingMode::ReadOnly {
            return control.role("img").label(format!("{}, {spoken}", self.label));
        }
        let control = control
            .role("slider")
            .label(self.label)
            .a11y_value(spoken)
            .range_value(f64::from(self.state.value().unwrap_or(0.0)), 0.0, f64::from(self.state.maximum()))
            .range_step(1.0 / f64::from(units));
        match input {
            Some(input) => keyboard(control.focusable(true), input),
            None => control.disabled(true),
        }
    }
}

fn input_target<S: 'static>(value: u16, width: f32, height: f32, key: &str, input: Rc<Input<S>>) -> El {
    let hover = Rc::clone(&input);
    let focus = key.to_owned();
    el().key(format!("{key}-choice-{value}"))
        .size(width, height)
        .hit()
        .cursor(Cursor::Pointer)
        .on_hover_change(move |s: &mut S, inside, tx| {
            hover.dispatch(s, tx, if inside { Event::Hover(value) } else { Event::Leave(value) });
        })
        .on_press_tx(move |s: &mut S, tx: &mut Tx| {
            input.dispatch(s, tx, Event::Choose(value));
            tx.focus(focus.clone(), false);
        })
}

fn keyboard<S: 'static>(control: El, input: Rc<Input<S>>) -> El {
    let step = Rc::clone(&input);
    let limit = Rc::clone(&input);
    let set = Rc::clone(&input);
    control
        .on_step(move |s: &mut S, delta, tx| step.dispatch(s, tx, Event::Step(delta)))
        .on_step_limit(move |s: &mut S, max, tx| limit.dispatch(s, tx, Event::Limit(max)))
        .on_set_value(move |s: &mut S, value, tx| {
            if value.is_finite() {
                let steps = (set.lens)(s).quantize(value);
                set.dispatch(s, tx, Event::Set(steps));
            }
        })
        .on_key(move |s: &mut S, event: &KeyEvent, tx: &mut Tx| {
            if event.mods.cmd || event.mods.ctrl || event.mods.alt || event.mods.logo {
                return false;
            }
            let forward = if tx.key_direction() == Direction::Rtl { -1 } else { 1 };
            let event = match event.key {
                Key::Left => Event::Step(-forward),
                Key::Right => Event::Step(forward),
                Key::Up => Event::Step(1),
                Key::Down => Event::Step(-1),
                Key::Home => Event::Limit(false),
                Key::End => Event::Limit(true),
                Key::Backspace | Key::Delete if input.allow_clear => Event::Clear,
                _ => return false,
            };
            input.dispatch(s, tx, event);
            true
        })
}
