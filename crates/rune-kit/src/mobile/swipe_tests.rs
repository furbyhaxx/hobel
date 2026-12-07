use super::*;

#[test]
fn absent_sides_do_not_reveal_and_a_short_fast_flick_opens() {
    let mut state = SwipeActionState::default();
    state.step(SwipeEvent::Start(0.0), 0.0, 80.0);
    assert!(state.step(SwipeEvent::Move(40.0), 0.0, 80.0).is_empty());
    state.step(SwipeEvent::End(900.0), 0.0, 80.0);
    assert_eq!(state.open_side(), None);
    state.step(SwipeEvent::Start(0.0), 0.0, 80.0);
    assert_eq!(state.step(SwipeEvent::Move(-20.0), 0.0, 80.0), Effects::one(SwipeEffect::Track(-20.0)));
    state.step(SwipeEvent::End(-500.0), 0.0, 80.0);
    assert_eq!(state.open_side(), Some(SwipeSide::Trailing));
}

#[test]
fn cancelling_a_drag_restores_the_open_side() {
    let mut state = SwipeActionState::default();
    state.step(SwipeEvent::Reveal(Some(SwipeSide::Leading)), 80.0, 80.0);
    state.step(SwipeEvent::Start(80.0), 80.0, 80.0);
    state.step(SwipeEvent::Move(-125.0), 80.0, 80.0);
    assert_eq!(
        state.step(SwipeEvent::Cancel, 80.0, 80.0),
        Effects::one(SwipeEffect::Settle { offset: 80.0, velocity: 0.0 })
    );
    state.close();
    assert_eq!(state.open_side(), None);
}
