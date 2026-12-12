use super::*;

#[test]
fn steady_pending_mouse_moves_allocate_nothing() {
    use super::super::pointer::claim::ClaimAxis;
    let mut arena = GestureArena::default();
    arena.begin_mouse(
        NodeId(1),
        ClaimCandidates {
            horizontal: Some(ClaimAxis {
                node: NodeId(2),
                threshold: 100.0,
            }),
            vertical: None,
        },
        |_| 1,
    );
    let before = crate::tooling::test_alloc::allocs();
    for _ in 0..1000 {
        assert_eq!(arena.move_mouse(1.0, 0.5), (None, false));
    }
    let after = crate::tooling::test_alloc::allocs();
    assert_eq!(after - before, 0);
}

#[test]
fn steady_touch_arena_queries_allocate_nothing() {
    let mut arena = GestureArena::default();
    arena.begin_press(7, NodeId(1));
    arena.add_candidate(7, NodeId(2), RecognizerKind::Drag(Axis::Horizontal));
    arena.close(7);
    assert!(arena.accept_on(7, RecognizerKind::Drag(Axis::Horizontal), Some(NodeId(2))));
    let before = crate::tooling::test_alloc::allocs();
    for _ in 0..1000 {
        assert!(arena.contains(7));
        assert!(arena.is_resolved(7));
        assert!(arena.accept_on(7, RecognizerKind::Drag(Axis::Horizontal), Some(NodeId(2))));
    }
    let after = crate::tooling::test_alloc::allocs();
    assert_eq!(after - before, 0);
}

#[test]
fn unmounted_mouse_candidate_cannot_claim() {
    use super::super::pointer::claim::ClaimAxis;
    let mut arena = GestureArena::default();
    arena.begin_mouse(
        NodeId(1),
        ClaimCandidates {
            horizontal: Some(ClaimAxis {
                node: NodeId(2),
                threshold: 4.0,
            }),
            vertical: Some(ClaimAxis {
                node: NodeId(3),
                threshold: 12.0,
            }),
        },
        |_| 1,
    );
    arena.step(ArenaEvent::NodeUnmounted(NodeId(2)), false);
    assert_eq!(arena.move_mouse(6.0, 0.0), (None, false));
    assert_eq!(
        arena.move_mouse(0.0, 13.0),
        (Some((NodeId(3), false)), true)
    );
}

fn arena() -> ArenaState {
    let mut state = ArenaState::default();
    step(&mut state, ArenaEvent::Down { pointer: 7 }, false);
    for (id, kind) in [(1, RecognizerKind::Tap), (2, RecognizerKind::LongPress)] {
        step(
            &mut state,
            ArenaEvent::Add {
                pointer: 7,
                id: RecognizerId(id),
                node: NodeId(id as u64),
                kind,
            },
            false,
        );
    }
    state
}

fn effects(state: &mut ArenaState, event: ArenaEvent) -> Vec<ArenaEffect> {
    step(state, event, false).into_iter().collect()
}

#[test]
fn first_accept_wins_and_cancels_others() {
    let mut state = arena();
    assert_eq!(
        effects(
            &mut state,
            ArenaEvent::Accept {
                pointer: 7,
                id: RecognizerId(2)
            }
        ),
        [
            ArenaEffect::Cancel(RecognizerId(1)),
            ArenaEffect::Won(RecognizerId(2)),
        ]
    );
    assert!(effects(
        &mut state,
        ArenaEvent::Accept {
            pointer: 7,
            id: RecognizerId(1)
        }
    )
    .is_empty());
}

#[test]
fn last_standing_wins_only_after_close() {
    let mut state = arena();
    assert!(effects(
        &mut state,
        ArenaEvent::Reject {
            pointer: 7,
            id: RecognizerId(1)
        }
    )
    .is_empty());
    assert_eq!(
        effects(
            &mut state,
            ArenaEvent::Close {
                pointer: 7,
                policy: ArenaClosePolicy::Sweep
            }
        ),
        [ArenaEffect::Won(RecognizerId(2))]
    );
}

#[test]
fn timer_holds_last_standing_until_expiry() {
    let mut state = arena();
    effects(
        &mut state,
        ArenaEvent::Reject {
            pointer: 7,
            id: RecognizerId(1),
        },
    );
    assert_eq!(
        effects(
            &mut state,
            ArenaEvent::Hold {
                pointer: 7,
                id: RecognizerId(2),
                attempt: Attempt(5),
                due: 3.0
            }
        ),
        [ArenaEffect::WakeAt {
            attempt: Attempt(5),
            due: 3.0
        }]
    );
    assert!(effects(
        &mut state,
        ArenaEvent::Close {
            pointer: 7,
            policy: ArenaClosePolicy::Sweep
        }
    )
    .is_empty());
    assert!(effects(
        &mut state,
        ArenaEvent::Release {
            pointer: 7,
            id: RecognizerId(2),
            attempt: Attempt(5),
            now: 2.9
        }
    )
    .is_empty());
    assert_eq!(
        effects(
            &mut state,
            ArenaEvent::Release {
                pointer: 7,
                id: RecognizerId(2),
                attempt: Attempt(5),
                now: 3.0
            }
        ),
        [ArenaEffect::Won(RecognizerId(2))]
    );
}

#[test]
fn stale_timer_does_not_release_replaced_hold() {
    let mut state = arena();
    effects(
        &mut state,
        ArenaEvent::Reject {
            pointer: 7,
            id: RecognizerId(1),
        },
    );
    effects(
        &mut state,
        ArenaEvent::Hold {
            pointer: 7,
            id: RecognizerId(2),
            attempt: Attempt(1),
            due: 1.0,
        },
    );
    effects(
        &mut state,
        ArenaEvent::Hold {
            pointer: 7,
            id: RecognizerId(2),
            attempt: Attempt(2),
            due: 2.0,
        },
    );
    effects(
        &mut state,
        ArenaEvent::Close {
            pointer: 7,
            policy: ArenaClosePolicy::Sweep,
        },
    );
    assert!(effects(
        &mut state,
        ArenaEvent::Release {
            pointer: 7,
            id: RecognizerId(2),
            attempt: Attempt(1),
            now: 3.0
        }
    )
    .is_empty());
    assert_eq!(
        effects(
            &mut state,
            ArenaEvent::Release {
                pointer: 7,
                id: RecognizerId(2),
                attempt: Attempt(2),
                now: 3.0
            }
        ),
        [ArenaEffect::Won(RecognizerId(2))]
    );
}

#[test]
fn unmount_cancels_pending_and_sweeps_survivor() {
    let mut state = arena();
    effects(
        &mut state,
        ArenaEvent::Close {
            pointer: 7,
            policy: ArenaClosePolicy::Sweep,
        },
    );
    assert_eq!(
        effects(&mut state, ArenaEvent::NodeUnmounted(NodeId(1))),
        [
            ArenaEffect::Cancel(RecognizerId(1)),
            ArenaEffect::Won(RecognizerId(2))
        ]
    );
    assert_eq!(
        effects(&mut state, ArenaEvent::NodeUnmounted(NodeId(2))),
        [ArenaEffect::Cancel(RecognizerId(2))]
    );
    assert!(matches!(state, ArenaState::Cancelled));
}

#[test]
fn system_cancel_cancels_all_and_ignores_other_pointer() {
    let mut state = arena();
    assert!(effects(&mut state, ArenaEvent::PointerCancel(8)).is_empty());
    assert_eq!(
        effects(&mut state, ArenaEvent::PointerCancel(7)),
        [
            ArenaEffect::Cancel(RecognizerId(1)),
            ArenaEffect::Cancel(RecognizerId(2))
        ]
    );
    assert!(matches!(state, ArenaState::Cancelled));
}

#[test]
fn held_close_waits_for_explicit_sweep_after_rejection() {
    let mut state = arena();
    effects(
        &mut state,
        ArenaEvent::Close {
            pointer: 7,
            policy: ArenaClosePolicy::Hold,
        },
    );
    assert!(effects(
        &mut state,
        ArenaEvent::Reject {
            pointer: 7,
            id: RecognizerId(1)
        }
    )
    .is_empty());
    assert_eq!(
        effects(
            &mut state,
            ArenaEvent::Close {
                pointer: 7,
                policy: ArenaClosePolicy::Sweep
            }
        ),
        [ArenaEffect::Won(RecognizerId(2))]
    );
}

#[test]
fn tracing_records_candidate_timer_and_winner() {
    let mut state = ArenaState::default();
    step(&mut state, ArenaEvent::Down { pointer: 7 }, true);
    let trace = |id, reason| {
        ArenaEffect::Trace(ArenaTrace {
            pointer: 7,
            mouse: false,
            id: RecognizerId(id),
            node: NodeId(1),
            kind: RecognizerKind::DoubleTap,
            reason,
        })
    };
    assert_eq!(
        step(
            &mut state,
            ArenaEvent::Add {
                pointer: 7,
                id: RecognizerId(1),
                node: NodeId(1),
                kind: RecognizerKind::DoubleTap
            },
            true
        )
        .into_iter()
        .collect::<Vec<_>>(),
        [trace(1, Reason::Candidate)]
    );
    assert_eq!(
        step(
            &mut state,
            ArenaEvent::Hold {
                pointer: 7,
                id: RecognizerId(1),
                attempt: Attempt(1),
                due: 1.0
            },
            true
        )
        .into_iter()
        .collect::<Vec<_>>(),
        [
            ArenaEffect::WakeAt {
                attempt: Attempt(1),
                due: 1.0
            },
            trace(1, Reason::TimerHeld)
        ]
    );
    step(
        &mut state,
        ArenaEvent::Close {
            pointer: 7,
            policy: ArenaClosePolicy::Sweep,
        },
        true,
    );
    assert_eq!(
        step(
            &mut state,
            ArenaEvent::Release {
                pointer: 7,
                id: RecognizerId(1),
                attempt: Attempt(1),
                now: 1.0
            },
            true
        )
        .into_iter()
        .collect::<Vec<_>>(),
        [
            trace(1, Reason::TimerReleased),
            ArenaEffect::Won(RecognizerId(1)),
            trace(1, Reason::LastStanding)
        ]
    );
}

#[test]
fn independent_pointers_and_reused_pointer_ids() {
    let mut arena = GestureArena::default();
    for pointer in [7, 8] {
        arena.step(ArenaEvent::Down { pointer }, false);
        arena.step(
            ArenaEvent::Add {
                pointer,
                id: RecognizerId(1),
                node: NodeId(pointer),
                kind: RecognizerKind::Tap,
            },
            false,
        );
    }
    assert_eq!(
        arena
            .step(ArenaEvent::PointerCancel(7), false)
            .into_iter()
            .collect::<Vec<_>>(),
        [PointerEffect {
            pointer: 7,
            effect: ArenaEffect::Cancel(RecognizerId(1))
        }]
    );
    assert_eq!(
        arena
            .step(
                ArenaEvent::Accept {
                    pointer: 8,
                    id: RecognizerId(1)
                },
                false
            )
            .into_iter()
            .collect::<Vec<_>>(),
        [PointerEffect {
            pointer: 8,
            effect: ArenaEffect::Won(RecognizerId(1))
        }]
    );
    arena.step(ArenaEvent::Finish(8), false);
    arena.step(ArenaEvent::Down { pointer: 7 }, false);
    arena.step(
        ArenaEvent::Add {
            pointer: 7,
            id: RecognizerId(2),
            node: NodeId(7),
            kind: RecognizerKind::Tap,
        },
        false,
    );
    assert_eq!(
        arena
            .step(
                ArenaEvent::Accept {
                    pointer: 7,
                    id: RecognizerId(2)
                },
                false
            )
            .into_iter()
            .collect::<Vec<_>>(),
        [PointerEffect {
            pointer: 7,
            effect: ArenaEffect::Won(RecognizerId(2))
        }]
    );
}

#[test]
fn unmount_is_delivered_to_every_pointer_competing_for_the_node() {
    let mut arena = GestureArena::default();
    for pointer in [1, 2] {
        arena.step(ArenaEvent::Down { pointer }, false);
        arena.step(
            ArenaEvent::Add {
                pointer,
                id: RecognizerId(1),
                node: NodeId(42),
                kind: RecognizerKind::Tap,
            },
            false,
        );
    }
    assert_eq!(
        arena
            .step(ArenaEvent::NodeUnmounted(NodeId(42)), false)
            .into_iter()
            .collect::<Vec<_>>(),
        [
            PointerEffect {
                pointer: 1,
                effect: ArenaEffect::Cancel(RecognizerId(1))
            },
            PointerEffect {
                pointer: 2,
                effect: ArenaEffect::Cancel(RecognizerId(1))
            }
        ]
    );
}

#[test]
fn automatically_selected_winner_accepts_its_subsequent_motion() {
    let mut arena = GestureArena::default();
    arena.step(ArenaEvent::Down { pointer: 1 }, false);
    arena.add_candidate(1, NodeId(4), RecognizerKind::Scroll(Axis::Vertical));
    arena.close(1);
    assert!(arena.accept_on(1, RecognizerKind::Scroll(Axis::Vertical), Some(NodeId(4))));
    assert!(!arena.accept_on(1, RecognizerKind::Scroll(Axis::Horizontal), Some(NodeId(4))));
}

#[test]
fn candidates_cancel_from_inner_to_outer() {
    let mut arena = GestureArena::default();
    arena.step(ArenaEvent::Down { pointer: 1 }, false);
    arena.add_candidate(1, NodeId(1), RecognizerKind::Tap);
    arena.add_candidate(1, NodeId(2), RecognizerKind::Drag(Axis::Horizontal));
    arena.order_candidates(1, |node| node.0 as usize);
    arena.close(1);
    assert_eq!(
        arena
            .step(
                ArenaEvent::Accept {
                    pointer: 1,
                    id: RecognizerId(1)
                },
                false
            )
            .into_iter()
            .collect::<Vec<_>>(),
        [
            PointerEffect {
                pointer: 1,
                effect: ArenaEffect::Cancel(RecognizerId(2))
            },
            PointerEffect {
                pointer: 1,
                effect: ArenaEffect::Won(RecognizerId(1))
            },
        ]
    );
}

#[test]
fn mouse_and_touch_zero_have_independent_arenas() {
    let mut arena = GestureArena::default();
    arena.begin_press(0, NodeId(1));
    arena.close(0);
    arena.begin_mouse(
        NodeId(2),
        ClaimCandidates {
            horizontal: Some(super::super::pointer::claim::ClaimAxis {
                node: NodeId(3),
                threshold: 4.0,
            }),
            vertical: None,
        },
        |_| 0,
    );
    assert!(arena.accept_mouse(NodeId(3), true));
    arena.finish_mouse();
    assert!(arena.accept(0, RecognizerKind::Tap));
}
