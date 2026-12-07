use super::*;
use crate::BackEdge;

#[test]
fn cancelling_a_drag_updates_live_progress_springs_back_and_does_not_dispatch_escape() {
    let mut state = State::default();
    assert!(step(
        &mut state,
        Event::Start {
            progress: 0.0,
            edge: BackEdge::Left
        }
    )
    .into_iter()
    .eq([Effect::UpdateGesture {
        progress: 0.0,
        edge: BackEdge::Left
    }]));
    assert!(step(
        &mut state,
        Event::Progress {
            progress: 0.6,
            edge: BackEdge::Left
        }
    )
    .into_iter()
    .eq([Effect::UpdateGesture {
        progress: 0.6,
        edge: BackEdge::Left
    }]));
    assert_eq!(
        state,
        State::Tracking {
            progress: 0.6,
            edge: BackEdge::Left
        }
    );
    assert!(step(&mut state, Event::Cancel)
        .into_iter()
        .eq([Effect::EndGesture { committed: false }]));
    assert!(step(
        &mut state,
        Event::Progress {
            progress: 0.9,
            edge: BackEdge::Left
        }
    )
    .is_empty());
    assert!(step(&mut state, Event::Cancel).is_empty());
    assert_eq!(state, State::Idle);
}

#[test]
fn a_swipe_or_discrete_back_dispatches_only_on_commit() {
    let mut state = State::default();
    assert!(step(
        &mut state,
        Event::Start {
            progress: 0.05,
            edge: BackEdge::Right
        }
    )
    .into_iter()
    .eq([Effect::UpdateGesture {
        progress: 0.05,
        edge: BackEdge::Right
    }]));
    assert!(step(
        &mut state,
        Event::Progress {
            progress: 1.1,
            edge: BackEdge::Right
        }
    )
    .into_iter()
    .eq([Effect::UpdateGesture {
        progress: 1.0,
        edge: BackEdge::Right
    }]));
    assert!(step(
        &mut state,
        Event::Progress {
            progress: f32::NAN,
            edge: BackEdge::Right
        }
    )
    .is_empty());
    assert_eq!(
        state,
        State::Tracking {
            progress: 1.0,
            edge: BackEdge::Right
        }
    );
    assert!(step(&mut state, Event::Commit)
        .into_iter()
        .eq([Effect::EndGesture { committed: true }, Effect::DispatchBack]));
    assert_eq!(state, State::Idle);
    // Second commit (discrete button/keyboard Back with no Start) emits DispatchBack only.
    assert!(step(&mut state, Event::Commit)
        .into_iter()
        .eq([Effect::DispatchBack]));
    assert_eq!(state, State::Idle);
}
