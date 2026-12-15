use hobel_motion::NodeId;

use crate::machine::{Attempt, Effects};
use super::pointer::claim::{ClaimCandidates, ClaimEffect, ClaimEvent, DragClaim, step_claim};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runtime) enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runtime) enum RecognizerKind {
    Tap,
    DoubleTap,
    LongPress,
    Drag(Axis),
    Scroll(Axis),
    TextSelect,
    PinchRotate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runtime) struct RecognizerId(pub u32);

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
    mouse: ArenaState,
    mouse_claim: DragClaim,
    tracing: bool,
    traces: Vec<ArenaTrace>,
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
    pub(super) fn set_tracing(&mut self, enabled: bool) {
        self.tracing = enabled;
    }

    pub(super) fn rebind_node(&mut self, old: NodeId, new: NodeId) {
        for state in self.entries.iter_mut().chain(std::iter::once(&mut self.mouse)) {
            let members = match state {
                ArenaState::Open { members, .. } | ArenaState::Closed { members, .. } | ArenaState::Resolved { members, .. } => members,
                ArenaState::Idle | ArenaState::Cancelled => continue,
            };
            for member in members.iter_mut().filter(|member| member.node == old) {
                member.node = new;
            }
        }
    }

    pub(super) fn has_traces(&self) -> bool {
        !self.traces.is_empty()
    }

    pub(super) fn take_traces(&mut self) -> std::vec::Drain<'_, ArenaTrace> {
        self.traces.drain(..)
    }

    pub(super) fn first_unmounted(
        &self,
        mut mounted: impl FnMut(NodeId) -> bool,
    ) -> Option<(NodeId, bool)> {
        self.entries.iter().chain(std::iter::once(&self.mouse)).find_map(|state| {
            let members = match state {
                ArenaState::Open { members, .. }
                | ArenaState::Closed { members, .. }
                | ArenaState::Resolved { members, .. } => members,
                ArenaState::Idle | ArenaState::Cancelled => return None,
            };
            members
                .iter()
                .find(|member| {
                    (live(member.disposition) || member.disposition == MemberDisposition::Accepted)
                        && !mounted(member.node)
                })
                .map(|member| {
                    (
                        member.node,
                        members.iter().any(|other| {
                            other.node == member.node
                                && other.kind == RecognizerKind::LongPress
                                && live(other.disposition)
                        }),
                    )
                })
        })
    }

    pub(super) fn begin_mouse(&mut self, node: NodeId, candidates: ClaimCandidates, mut depth: impl FnMut(NodeId) -> usize) {
        self.mouse = ArenaState::default();
        self.mouse_claim = DragClaim::Unchecked;
        step_claim(&mut self.mouse_claim, ClaimEvent::Discover(candidates));
        self.step_mouse(ArenaEvent::Down { pointer: 0 });
        for (id, node, kind) in [
            (RecognizerId(1), Some(node), RecognizerKind::Tap),
            (RecognizerId(4), Some(node), RecognizerKind::DoubleTap),
            (RecognizerId(2), candidates.horizontal.map(|c| c.node), RecognizerKind::Drag(Axis::Horizontal)),
            (RecognizerId(3), candidates.vertical.map(|c| c.node), RecognizerKind::Drag(Axis::Vertical)),
        ] {
            if let Some(node) = node {
                self.step_mouse(ArenaEvent::Add { pointer: 0, id, node, kind });
            }
        }
        if let ArenaState::Open { members, .. } = &mut self.mouse {
            members.sort_by_key(|member| std::cmp::Reverse(depth(member.node)));
        }
        self.step_mouse(ArenaEvent::Close { pointer: 0, policy: ArenaClosePolicy::Hold });
    }

    fn step_mouse(&mut self, event: ArenaEvent) -> Effects<ArenaEffect> {
        let mut effects = Effects::none();
        for effect in step(&mut self.mouse, event, self.tracing) {
            let effect = if let ArenaEffect::Trace(mut trace) = effect {
                trace.mouse = true;
                self.traces.push(trace);
                ArenaEffect::Trace(trace)
            } else { effect };
            effects.push(effect);
        }
        effects
    }

    pub(super) fn accept_mouse(&mut self, node: NodeId, horizontal: bool) -> bool {
        let kind = RecognizerKind::Drag(if horizontal { Axis::Horizontal } else { Axis::Vertical });
        let member = match &self.mouse {
            ArenaState::Open { members, .. } | ArenaState::Closed { members, .. } => members.iter()
                .find(|member| member.node == node && member.kind == kind && live(member.disposition)).map(|member| member.id),
            _ => None,
        };
        member.is_some_and(|id| self.step_mouse(ArenaEvent::Accept { pointer: 0, id })
            .into_iter().any(|effect| effect == ArenaEffect::Won(id)))
    }

    pub(super) fn move_mouse(&mut self, dx: f32, dy: f32) -> (Option<(NodeId, bool)>, bool) {
        if let DragClaim::Pending(mut candidates) = self.mouse_claim {
            let live_axis = |id| match &self.mouse {
                ArenaState::Open { members, .. } | ArenaState::Closed { members, .. } => members.iter().any(|m| m.id == id && live(m.disposition)),
                _ => false,
            };
            if !live_axis(RecognizerId(2)) { candidates.horizontal = None; }
            if !live_axis(RecognizerId(3)) { candidates.vertical = None; }
            self.mouse_claim = DragClaim::Pending(candidates);
        }
        let old = self.mouse_claim;
        let effects = step_claim(&mut self.mouse_claim, ClaimEvent::Move { dx, dy });
        let claim = effects.into_iter().find_map(|effect| match effect {
            ClaimEffect::Claim { node, horizontal } => self.accept_mouse(node, horizontal).then_some((node, horizontal)),
        });
        if claim.is_none() && let DragClaim::Pending(before) = old {
            let after = match self.mouse_claim { DragClaim::Pending(c) => c, _ => ClaimCandidates::default() };
            if before.horizontal.is_some() && after.horizontal.is_none() { self.step_mouse(ArenaEvent::Reject { pointer: 0, id: RecognizerId(2) }); }
            if before.vertical.is_some() && after.vertical.is_none() { self.step_mouse(ArenaEvent::Reject { pointer: 0, id: RecognizerId(3) }); }
        }
        (claim, matches!(self.mouse_claim, DragClaim::Settled))
    }

    pub(super) fn finish_mouse(&mut self) {
        self.step_mouse(ArenaEvent::Finish(0));
        self.mouse_claim = DragClaim::Settled;
    }

    pub(super) fn release_mouse(&mut self, click: bool, double: bool) {
        if matches!(self.mouse, ArenaState::Resolved { .. }) {
            self.finish_mouse();
            return;
        }
        if click {
            self.step_mouse(ArenaEvent::Accept { pointer: 0, id: RecognizerId(if double { 4 } else { 1 }) });
        } else {
            self.step_mouse(ArenaEvent::PointerCancel(0));
        }
        self.finish_mouse();
    }

    #[cfg(test)]
    pub(super) fn mouse_winner(&self) -> Option<(RecognizerKind, NodeId)> {
        match &self.mouse {
            ArenaState::Resolved { members, winner, .. } => members.iter()
                .find(|member| member.id == *winner).map(|member| (member.kind, member.node)),
            _ => None,
        }
    }

    pub(super) fn begin_pinch(&mut self, pointer: u64, node: NodeId) {
        self.step(ArenaEvent::Finish(pointer), false);
        self.step(ArenaEvent::Down { pointer }, false);
        self.add_candidate(pointer, node, RecognizerKind::PinchRotate);
        self.close(pointer);
        self.accept(pointer, RecognizerKind::PinchRotate);
    }

    pub(super) fn begin_press(&mut self, pointer: u64, node: NodeId) {
        self.step(ArenaEvent::Down { pointer }, false);
        for (id, kind) in [
            (RecognizerId(1), RecognizerKind::Tap),
            (RecognizerId(2), RecognizerKind::DoubleTap),
            (RecognizerId(3), RecognizerKind::LongPress),
        ] {
            self.step(
                ArenaEvent::Add {
                    pointer,
                    id,
                    node,
                    kind,
                },
                false,
            );
        }
    }

    pub(super) fn hold_press(&mut self, pointer: u64, attempt: Attempt, due: f64) {
        self.step(
            ArenaEvent::Hold {
                pointer,
                id: RecognizerId(3),
                attempt,
                due,
            },
            false,
        );
    }

    pub(super) fn release_hold(&mut self, pointer: u64, attempt: Attempt, now: f64) {
        self.step(
            ArenaEvent::Release {
                pointer,
                id: RecognizerId(3),
                attempt,
                now,
            },
            false,
        );
    }

    pub(super) fn add_candidate(&mut self, pointer: u64, node: NodeId, kind: RecognizerKind) {
        let id = self.entries.iter().find_map(|state| match state {
            ArenaState::Open {
                pointer: p,
                members,
            } if *p == pointer
                && !members
                    .iter()
                    .any(|member| member.node == node && member.kind == kind) =>
            {
                Some(RecognizerId(members.len() as u32 + 1))
            }
            _ => None,
        });
        if let Some(id) = id {
            self.step(
                ArenaEvent::Add {
                    pointer,
                    id,
                    node,
                    kind,
                },
                false,
            );
        }
    }

    pub(super) fn close(&mut self, pointer: u64) {
        self.step(
            ArenaEvent::Close {
                pointer,
                policy: ArenaClosePolicy::Sweep,
            },
            false,
        );
    }

    pub(super) fn order_candidates(&mut self, pointer: u64, mut depth: impl FnMut(NodeId) -> usize) {
        for state in &mut self.entries {
            if let ArenaState::Open { pointer: p, members } = state && *p == pointer {
                members.sort_by_key(|member| std::cmp::Reverse(depth(member.node)));
                break;
            }
        }
    }

    pub(super) fn contains(&self, pointer: u64) -> bool {
        self.entries
            .iter()
            .any(|state| state.pointer() == Some(pointer))
    }

    pub(super) fn is_resolved(&self, pointer: u64) -> bool {
        self.entries
            .iter()
            .any(|state| matches!(state, ArenaState::Resolved { pointer: p, .. } if *p == pointer))
    }

    #[cfg(test)]
    pub(super) fn winner(&self, pointer: u64) -> Option<(RecognizerKind, NodeId)> {
        self.entries.iter().find_map(|state| match state {
            ArenaState::Resolved {
                pointer: p,
                members,
                winner,
            } if *p == pointer => members
                .iter()
                .find(|member| member.id == *winner)
                .map(|member| (member.kind, member.node)),
            _ => None,
        })
    }

    pub(super) fn accept(&mut self, pointer: u64, kind: RecognizerKind) -> bool {
        self.accept_on(pointer, kind, None)
    }

    pub(super) fn accept_on(
        &mut self,
        pointer: u64,
        kind: RecognizerKind,
        node: Option<NodeId>,
    ) -> bool {
        if let Some((members, winner)) = self.entries.iter().find_map(|state| match state {
            ArenaState::Resolved {
                pointer: p,
                members,
                winner,
            } if *p == pointer => Some((members, winner)),
            _ => None,
        }) {
            return members.iter().any(|member| {
                member.id == *winner
                    && member.kind == kind
                    && node.is_none_or(|node| member.node == node)
            });
        }
        let member = self.entries.iter().find_map(|state| match state {
            ArenaState::Open {
                pointer: p,
                members,
            }
            | ArenaState::Closed {
                pointer: p,
                members,
                ..
            } if *p == pointer => members
                .iter()
                .find(|member| {
                    member.kind == kind
                        && node.is_none_or(|node| member.node == node)
                        && live(member.disposition)
                })
                .map(|member| member.id),
            _ => None,
        });
        member.is_some_and(|id| {
            self.step(ArenaEvent::Accept { pointer, id }, false)
                .into_iter()
                .any(|effect| effect.effect == ArenaEffect::Won(id))
        })
    }

    pub(super) fn step(&mut self, event: ArenaEvent, tracing: bool) -> Effects<PointerEffect> {
        let tracing = tracing || self.tracing;
        if matches!(event, ArenaEvent::FocusLost | ArenaEvent::NodeUnmounted(_)) {
            self.step_mouse(event);
        }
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
                for effect in step(state, event, tracing) {
                    if self.tracing
                        && let ArenaEffect::Trace(trace) = effect
                    {
                        self.traces.push(trace);
                    }
                    effects.push(PointerEffect {
                        pointer: id,
                        effect,
                    });
                }
            }
        }
        effects
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runtime) enum Reason {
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
pub(in crate::runtime) struct ArenaTrace {
    pub(in crate::runtime) pointer: u64,
    pub(in crate::runtime) mouse: bool,
    pub(in crate::runtime) id: RecognizerId,
    pub(in crate::runtime) node: NodeId,
    pub(in crate::runtime) kind: RecognizerKind,
    pub(in crate::runtime) reason: Reason,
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
    member: Member,
    reason: Reason,
) {
    if tracing {
        effects.push(ArenaEffect::Trace(ArenaTrace {
            pointer,
            mouse: false,
            id: member.id,
            node: member.node,
            kind: member.kind,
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
            record(&mut effects, tracing, pointer, *member, reason);
        } else if live(member.disposition) {
            member.disposition = MemberDisposition::Rejected;
            effects.push(ArenaEffect::Cancel(member.id));
            record(&mut effects, tracing, pointer, *member, Reason::Lost);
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
                let member = Member { id, node, kind, disposition: MemberDisposition::Pending };
                members.push(member);
                record(&mut effects, tracing, pointer, member, Reason::Candidate);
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
                record(&mut effects, tracing, pointer, *member, Reason::Rejected);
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
                record(&mut effects, tracing, pointer, *member, Reason::TimerHeld);
            }
        }
        ArenaEvent::Release { pointer: p, id, attempt, now } if p == pointer && winner.is_none() => {
            if let Some(member) = members.iter_mut().find(|m| m.id == id && matches!(m.disposition, MemberDisposition::Held { attempt: a, due } if a == attempt && now >= due)) {
                member.disposition = MemberDisposition::Pending;
                record(&mut effects, tracing, pointer, *member, Reason::TimerReleased);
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
                record(&mut effects, tracing, pointer, *member, Reason::Unmounted);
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
                record(&mut effects, tracing, pointer, *member, reason);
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

#[cfg(test)]
#[path = "arena_integration_tests.rs"]
mod integration_tests;
