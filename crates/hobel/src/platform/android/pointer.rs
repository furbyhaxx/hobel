//! Android mouse button transitions and physical wheel units.

use crate::input::host_events::WheelInput;
use crate::machine::Effects;
use crate::{GesturePhase, Mods, PointerButton};

const ACTION_DOWN: i32 = 0;
const ACTION_UP: i32 = 1;
const ACTION_MOVE: i32 = 2;
const ACTION_CANCEL: i32 = 3;
const ACTION_HOVER_MOVE: i32 = 7;
const ACTION_HOVER_ENTER: i32 = 9;
const ACTION_HOVER_EXIT: i32 = 10;
const ACTION_BUTTON_PRESS: i32 = 11;
const ACTION_BUTTON_RELEASE: i32 = 12;

const BUTTONS: [(i32, PointerButton); 3] = [
    (1, PointerButton::Primary),
    (2, PointerButton::Secondary),
    (4, PointerButton::Middle),
];
const BUTTON_PRIMARY: i32 = 1;
const BUTTON_MASK: i32 = 7;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum State {
    #[default]
    Released,
    Held(i32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Event {
    Motion { action: i32, buttons: i32, changed: i32, at: (f32, f32), mods: Mods },
    Wheel { at: (f32, f32), axes: (f32, f32), factors: (f32, f32), mods: Mods },
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Effect {
    Move((f32, f32)),
    Leave,
    Cancel,
    Button { at: (f32, f32), button: PointerButton, pressed: bool, mods: Mods },
    Wheel { at: (f32, f32), input: WheelInput },
}

// Android's AXIS_VSCROLL is positive away from the user and AXIS_HSCROLL positive to the right;
// `WheelInput` keeps winit's signs, where positive moves the content right and down.
fn wheel_input(axes: (f32, f32), factors: (f32, f32), density: f32, mods: Mods) -> Option<WheelInput> {
    let (horizontal, vertical) = axes;
    let (dx, dy) = (-horizontal * factors.0 / density, vertical * factors.1 / density);
    if !dx.is_finite() || !dy.is_finite() || (dx == 0.0 && dy == 0.0) {
        return None;
    }
    let notch = horizontal.fract() == 0.0 && vertical.fract() == 0.0;
    Some(WheelInput {
        dx, dy, ticks: (notch && vertical != 0.0).then_some(vertical), mods,
        phase: GesturePhase::Moved, precise: !notch, notch, pinch: true,
    })
}

pub(super) fn step(state: &mut State, event: Event, density: f32) -> Effects<Effect> {
    let mut effects = Effects::none();
    let (action, buttons, changed, at, mods) = match event {
        Event::Motion { action, buttons, changed, at, mods } => (action, buttons, changed, at, mods),
        Event::Wheel { at, axes, factors, mods } => {
            if at.0.is_finite() && at.1.is_finite() && let Some(input) = wheel_input(axes, factors, density, mods) {
                effects.push(Effect::Wheel { at, input });
            }
            return effects;
        }
        Event::Cancel => (ACTION_CANCEL, 0, 0, (0.0, 0.0), Mods::default()),
    };
    let held = match *state { State::Released => 0, State::Held(held) => held };
    if action == ACTION_CANCEL {
        *state = State::Released;
        if held != 0 || matches!(event, Event::Motion { .. }) { effects.push(Effect::Cancel); }
        return effects;
    }
    if action == ACTION_HOVER_EXIT {
        effects.push(Effect::Leave);
        return effects;
    }
    if !at.0.is_finite() || !at.1.is_finite() { return effects; }
    let next = match action {
        ACTION_MOVE | ACTION_HOVER_ENTER | ACTION_HOVER_MOVE => {
            effects.push(Effect::Move(at));
            return effects;
        }
        // Android's input shell (and some synthesized clicks) sends DOWN with no button bits.
        ACTION_DOWN if buttons == 0 => BUTTON_PRIMARY,
        ACTION_DOWN => buttons,
        ACTION_UP => 0,
        ACTION_BUTTON_PRESS => buttons | changed,
        ACTION_BUTTON_RELEASE => buttons & !changed,
        _ => return effects,
    } & BUTTON_MASK;
    *state = if next == 0 { State::Released } else { State::Held(next) };
    // DOWN/UP and BUTTON_PRESS/RELEASE can report the same transition on separate routes.
    for (bit, button) in BUTTONS {
        if (held ^ next) & bit != 0 {
            effects.push(Effect::Button { at, button, pressed: next & bit != 0, mods });
        }
    }
    effects
}

#[cfg(test)]
#[path = "pointer_tests.rs"]
mod tests;
