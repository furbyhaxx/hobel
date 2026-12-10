use hobel_motion::NodeId;

use crate::machine::{Attempt, Effects};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RecognizerKind {
    Tap,
    DoubleTap,
    LongPress,
    Drag(Axis),
    Scroll(Axis),
    TextSelect,
    PinchRotate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RecognizerId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum MemberDisposition {
    Pending,
    Held { attempt: Attempt, due: f64 },
    Accepted,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Member {
    pub(super) id: RecognizerId,
    pub(super) node: NodeId,
    pub(super) kind: RecognizerKind,
    pub(super) disposition: MemberDisposition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ArenaClosePolicy {
    Hold,
    Sweep,
}

#[derive(Debug, Default)]
pub(super) enum ArenaState {
    #[default]
    Idle,
    Open {
        pointer: u64,
        members: Vec<Member>,
    },
    Closed {
        pointer: u64,
        members: Vec<Member>,
        policy: ArenaClosePolicy,
    },
    Resolved {
        pointer: u64,
        members: Vec<Member>,
        winner: RecognizerId,
    },
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ArenaEvent {
    Down {
        pointer: u64,
    },
    Add {
        pointer: u64,
        id: RecognizerId,
        node: NodeId,
        kind: RecognizerKind,
    },
    Close {
        pointer: u64,
        policy: ArenaClosePolicy,
    },
    Accept {
        pointer: u64,
        id: RecognizerId,
    },
    Reject {
        pointer: u64,
        id: RecognizerId,
    },
    Hold {
        pointer: u64,
        id: RecognizerId,
        attempt: Attempt,
        due: f64,
    },
    Release {
        pointer: u64,
        id: RecognizerId,
        attempt: Attempt,
        now: f64,
    },
    NodeUnmounted(NodeId),
    FocusLost,
    PointerCancel(u64),
    Finish(u64),
}

#[derive(Debug, Default)]
pub(super) struct GestureArena {
    entries: Vec<ArenaState>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PointerEffect {
    pub(super) pointer: u64,
    pub(super) effect: ArenaEffect,
}

impl ArenaState {
    fn pointer(&self) -> Option<u64> {
        match self {
            Self::Open { pointer, .. }
            | Self::Closed { pointer, .. }
            | Self::Resolved { pointer, .. } => Some(*pointer),
            Self::Idle | Self::Cancelled => None,
        }
    }
}

impl GestureArena {
    pub(super) fn step(&mut self, event: ArenaEvent, tracing: bool) -> Effects<PointerEffect> {
        let pointer = match event {
            ArenaEvent::Down { pointer }
            | ArenaEvent::Add { pointer, .. }
            | ArenaEvent::Close { pointer, .. }
            | ArenaEvent::Accept { pointer, .. }
            | ArenaEvent::Reject { pointer, .. }
            | ArenaEvent::Hold { pointer, .. }
            | ArenaEvent::Release { pointer, .. }
            | ArenaEvent::PointerCancel(pointer)
            | ArenaEvent::Finish(pointer) => Some(pointer),
            ArenaEvent::NodeUnmounted(_) | ArenaEvent::FocusLost => None,
        };
        if let ArenaEvent::Down { pointer } = event
            && !self
                .entries
                .iter()
                .any(|state| state.pointer() == Some(pointer))
        {
            if let Some(state) = self
                .entries
                .iter_mut()
                .find(|state| state.pointer().is_none())
            {
                step(state, event, tracing);
                return Effects::none();
            }
            let mut state = ArenaState::default();
            step(&mut state, event, tracing);
            self.entries.push(state);
            return Effects::none();
        }
        let mut effects = Effects::none();
        for state in &mut self.entries {
            if let Some(id) = state.pointer()
                && (pointer.is_none() || Some(id) == pointer)
            {
                effects.extend(step(state, event, tracing).into_iter().map(|effect| {
                    PointerEffect {
                        pointer: id,
                        effect,
                    }
                }));
            }
        }
        effects
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reason {
    Candidate,
    TimerHeld,
    TimerReleased,
    Accepted,
    LastStanding,
    Lost,
    Rejected,
    Unmounted,
    FocusLost,
    PointerCancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ArenaTrace {
    pub(super) pointer: u64,
    pub(super) id: RecognizerId,
    pub(super) reason: Reason,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ArenaEffect {
    Won(RecognizerId),
    Cancel(RecognizerId),
    WakeAt { attempt: Attempt, due: f64 },
    Trace(ArenaTrace),
}

fn live(disposition: MemberDisposition) -> bool {
    matches!(
        disposition,
        MemberDisposition::Pending | MemberDisposition::Held { .. }
    )
}

fn record(
    effects: &mut Effects<ArenaEffect>,
    tracing: bool,
    pointer: u64,
    id: RecognizerId,
    reason: Reason,
) {
    if tracing {
        effects.push(ArenaEffect::Trace(ArenaTrace {
            pointer,
            id,
            reason,
        }));
    }
}

fn win(
    pointer: u64,
    members: &mut [Member],
    winner: RecognizerId,
    reason: Reason,
    tracing: bool,
) -> Effects<ArenaEffect> {
    let mut effects = Effects::none();
    for member in members {
        if member.id == winner {
            member.disposition = MemberDisposition::Accepted;
            effects.push(ArenaEffect::Won(winner));
            record(&mut effects, tracing, pointer, winner, reason);
        } else if live(member.disposition) {
            member.disposition = MemberDisposition::Rejected;
            effects.push(ArenaEffect::Cancel(member.id));
            record(&mut effects, tracing, pointer, member.id, Reason::Lost);
        }
    }
    effects
}

fn sweep(
    pointer: u64,
    members: &mut [Member],
    tracing: bool,
) -> (Option<RecognizerId>, Effects<ArenaEffect>) {
    let mut pending = members.iter().filter(|m| live(m.disposition));
    let first = pending.next();
    if let Some(member) = first
        && pending.next().is_none()
        && member.disposition == MemberDisposition::Pending
    {
        let id = member.id;
        return (
            Some(id),
            win(pointer, members, id, Reason::LastStanding, tracing),
        );
    }
    (None, Effects::none())
}

pub(super) fn step(
    state: &mut ArenaState,
    event: ArenaEvent,
    tracing: bool,
) -> Effects<ArenaEffect> {
    if let ArenaEvent::Down { pointer } = event {
        if matches!(state, ArenaState::Idle | ArenaState::Cancelled) {
            *state = ArenaState::Open {
                pointer,
                members: Vec::new(),
            };
        }
        return Effects::none();
    }
    let (pointer, members, policy, winner) = match state {
        ArenaState::Open { pointer, members } => (*pointer, members, None, None),
        ArenaState::Closed {
            pointer,
            members,
            policy,
        } => (*pointer, members, Some(*policy), None),
        ArenaState::Resolved {
            pointer,
            members,
            winner,
        } => (
            *pointer,
            members,
            Some(ArenaClosePolicy::Sweep),
            Some(*winner),
        ),
        ArenaState::Idle | ArenaState::Cancelled => return Effects::none(),
    };
    let mut effects = Effects::none();
    let mut close = policy;
    let mut resolved = winner;
    let mut cancel_all = false;
    match event {
        ArenaEvent::Add { pointer: p, id, node, kind } if p == pointer && policy.is_none() => {
            if !members.iter().any(|m| m.id == id) {
                members.push(Member { id, node, kind, disposition: MemberDisposition::Pending });
                record(&mut effects, tracing, pointer, id, Reason::Candidate);
            }
        }
        ArenaEvent::Close { pointer: p, policy: next } if p == pointer && winner.is_none() => {
            close = Some(next);
            if next == ArenaClosePolicy::Sweep {
                (resolved, effects) = sweep(pointer, members, tracing);
            }
        }
        ArenaEvent::Accept { pointer: p, id } if p == pointer && winner.is_none() => {
            if members.iter().any(|m| m.id == id && live(m.disposition)) {
                effects = win(pointer, members, id, Reason::Accepted, tracing);
                resolved = Some(id);
            }
        }
        ArenaEvent::Reject { pointer: p, id } if p == pointer && winner.is_none() => {
            if let Some(member) = members.iter_mut().find(|m| m.id == id && live(m.disposition)) {
                member.disposition = MemberDisposition::Rejected;
                record(&mut effects, tracing, pointer, id, Reason::Rejected);
                if policy == Some(ArenaClosePolicy::Sweep) {
                    let (w, more) = sweep(pointer, members, tracing);
                    resolved = w;
                    effects.extend(more);
                }
            }
        }
        ArenaEvent::Hold { pointer: p, id, attempt, due } if p == pointer && winner.is_none() => {
            if let Some(member) = members.iter_mut().find(|m| m.id == id && live(m.disposition)) {
                member.disposition = MemberDisposition::Held { attempt, due };
                effects.push(ArenaEffect::WakeAt { attempt, due });
                record(&mut effects, tracing, pointer, id, Reason::TimerHeld);
            }
        }
        ArenaEvent::Release { pointer: p, id, attempt, now } if p == pointer && winner.is_none() => {
            if let Some(member) = members.iter_mut().find(|m| m.id == id && matches!(m.disposition, MemberDisposition::Held { attempt: a, due } if a == attempt && now >= due)) {
                member.disposition = MemberDisposition::Pending;
                record(&mut effects, tracing, pointer, id, Reason::TimerReleased);
                if policy == Some(ArenaClosePolicy::Sweep) {
                    let (w, more) = sweep(pointer, members, tracing);
                    resolved = w;
                    effects.extend(more);
                }
            }
        }
        ArenaEvent::NodeUnmounted(node) => {
            for member in members.iter_mut().filter(|m| m.node == node && (live(m.disposition) || m.disposition == MemberDisposition::Accepted)) {
                member.disposition = MemberDisposition::Rejected;
                effects.push(ArenaEffect::Cancel(member.id));
                record(&mut effects, tracing, pointer, member.id, Reason::Unmounted);
                if winner == Some(member.id) { cancel_all = true; }
            }
            if policy == Some(ArenaClosePolicy::Sweep) && winner.is_none() {
                let (w, more) = sweep(pointer, members, tracing);
                resolved = w;
                effects.extend(more);
            }
        }
        ArenaEvent::FocusLost | ArenaEvent::PointerCancel(_) if matches!(event, ArenaEvent::FocusLost) || event == ArenaEvent::PointerCancel(pointer) => {
            let reason = if matches!(event, ArenaEvent::FocusLost) { Reason::FocusLost } else { Reason::PointerCancel };
            for member in members.iter_mut().filter(|m| live(m.disposition) || m.disposition == MemberDisposition::Accepted) {
                member.disposition = MemberDisposition::Rejected;
                effects.push(ArenaEffect::Cancel(member.id));
                record(&mut effects, tracing, pointer, member.id, reason);
            }
            cancel_all = true;
        }
        ArenaEvent::Finish(p) if p == pointer => cancel_all = true,
        _ => {}
    }
    if cancel_all {
        *state = ArenaState::Cancelled;
    } else if let Some(id) = resolved {
        let members = std::mem::take(members);
        *state = ArenaState::Resolved {
            pointer,
            members,
            winner: id,
        };
    } else if let Some(policy) = close {
        let members = std::mem::take(members);
        *state = ArenaState::Closed {
            pointer,
            members,
            policy,
        };
    }
    effects
}

#[cfg(test)]
#[path = "arena_tests.rs"]
mod tests;
