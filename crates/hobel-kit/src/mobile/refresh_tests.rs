use super::*;

#[test]
fn only_release_past_the_threshold_refreshes() {
    use PullToRefreshEvent as E;
    let mut state = PullToRefreshState::default();
    state.step(E::Pull(55.0));
    assert_eq!(state.step(E::Release), Effects::one(PullToRefreshEffect::Settle(0.0)));
    state.step(E::Settled);
    assert_eq!(state.phase(), PullToRefreshPhase::Idle);
    state.step(E::Pull(90.0));
    assert_eq!(state.step(E::Cancel), Effects::one(PullToRefreshEffect::Settle(0.0)));
    state.step(E::Pull(56.0));
    assert_eq!(state.step(E::Release), Effects::two(PullToRefreshEffect::Settle(REST), PullToRefreshEffect::Refresh));
    assert!(state.step(E::Refresh).is_empty());
    assert!(state.step(E::Pull(70.0)).is_empty());
    state.complete();
    assert_eq!(state.phase(), PullToRefreshPhase::Settling);
    state.step(E::Settled);
    assert_eq!(state.phase(), PullToRefreshPhase::Idle);
}
