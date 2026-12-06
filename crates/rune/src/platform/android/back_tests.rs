use super::*;

#[test]
fn cancelling_a_drag_does_not_dispatch_escape() {
    let mut state = State::default();
    assert!(step(&mut state, Event::Start).is_empty());
    assert!(step(&mut state, Event::Progress(0.6)).is_empty());
    assert_eq!(state, State::Tracking { progress: 0.6 });
    assert!(step(&mut state, Event::Cancel).is_empty());
    assert!(step(&mut state, Event::Progress(0.9)).is_empty());
    assert_eq!(state, State::Idle);
}

#[test]
fn a_swipe_or_discrete_back_dispatches_only_on_commit() {
    let mut state = State::default();
    assert!(step(&mut state, Event::Start).is_empty());
    assert!(step(&mut state, Event::Progress(1.1)).is_empty());
    assert!(step(&mut state, Event::Progress(f32::NAN)).is_empty());
    assert_eq!(state, State::Tracking { progress: 1.0 });
    for _ in 0..2 {
        assert!(step(&mut state, Event::Commit).into_iter().eq([Effect::DispatchBack]));
        assert_eq!(state, State::Idle);
    }
}
