use super::*;

const AT: (f32, f32) = (108.0, 120.0);

fn motion(state: &mut State, action: i32, buttons: i32, changed: i32) -> Vec<Effect> {
    step(state, Event::Motion { action, buttons, changed, at: AT, mods: Mods::default() }, 3.0)
        .into_iter().collect()
}

fn button(button: PointerButton, pressed: bool) -> Effect {
    Effect::Button { at: AT, button, pressed, mods: Mods::default() }
}

#[test]
fn mouse_button_pairs_do_not_synthesize_primary_or_dispatch_twice() {
    let mut state = State::default();
    assert_eq!(motion(&mut state, ACTION_DOWN, 2, 0), [button(PointerButton::Secondary, true)]);
    assert!(motion(&mut state, ACTION_BUTTON_PRESS, 2, 2).is_empty());
    assert_eq!(motion(&mut state, ACTION_BUTTON_PRESS, 6, 4), [button(PointerButton::Middle, true)]);
    assert_eq!(motion(&mut state, ACTION_BUTTON_RELEASE, 4, 2), [button(PointerButton::Secondary, false)]);
    assert_eq!(motion(&mut state, ACTION_BUTTON_RELEASE, 0, 4), [button(PointerButton::Middle, false)]);
    assert!(motion(&mut state, ACTION_UP, 0, 0).is_empty());
}

#[test]
fn synthesized_primary_and_hover_do_not_enter_the_touch_state() {
    let mut state = State::default();
    assert_eq!(motion(&mut state, ACTION_HOVER_ENTER, 0, 0), [Effect::Move(AT)]);
    assert_eq!(motion(&mut state, ACTION_DOWN, 0, 0), [button(PointerButton::Primary, true)]);
    assert_eq!(motion(&mut state, ACTION_MOVE, 0, 0), [Effect::Move(AT)]);
    assert_eq!(motion(&mut state, ACTION_CANCEL, 0, 0), [Effect::Cancel]);
    assert!(motion(&mut state, ACTION_UP, 0, 0).is_empty());
    assert_eq!(motion(&mut state, ACTION_HOVER_EXIT, 0, 0), [Effect::Leave]);
}

#[test]
fn wheel_preserves_fractional_axes_in_density_independent_points_at_the_event_position() {
    let mut state = State::default();
    let mods = Mods { shift: true, ..Mods::default() };
    let effects: Vec<_> = step(&mut state, Event::Wheel {
        at: AT, axes: (-0.5, -1.5), factors: (120.0, 72.0), mods,
    }, 3.0).into_iter().collect();
    assert!(matches!(effects.as_slice(), [Effect::Wheel { at: AT, input }]
        if input.dx == -20.0 && input.dy == 36.0 && input.mods == mods && input.precise && !input.notch));

    let wheel = wheel_input((1.0, 2.0), (120.0, 72.0), 3.0, Mods::default()).unwrap();
    assert_eq!((wheel.dx, wheel.dy, wheel.ticks, wheel.notch), (40.0, -48.0, Some(-2.0), true));
    assert!(wheel_input((0.0, 0.0), (120.0, 72.0), 3.0, mods).is_none());
}
