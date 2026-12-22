use hobel_motion::NodeId;

use super::arena::{ArenaEvent, Axis, RecognizerKind};
use super::touch_machine::SlopResolution;
use super::*;

fn axis(horizontal: bool) -> Axis {
    if horizontal {
        Axis::Horizontal
    } else {
        Axis::Vertical
    }
}

pub(super) fn arena_depth(tree: &crate::runtime::types::TreeState, node: NodeId) -> usize {
    let mut at = tree.node_index.get(&node).copied();
    let mut depth = 0;
    while let Some(i) = at {
        depth += 1;
        at = tree.nodes[i].parent;
    }
    depth
}

impl RuntimeCore {
    pub(super) fn sync_arena_tracing(&mut self) {
        let enabled = self.frame.record_events() || self.frame.tracing_channels();
        #[cfg(all(any(debug_assertions, feature = "tooling"), not(target_arch = "wasm32")))]
        let enabled = enabled || self.host.inspector.as_ref().is_some_and(|i| i.gestures.is_some());
        self.pointer.arena.set_tracing(enabled);
    }

    pub(super) fn flush_arena_traces(&mut self) {
        if !self.pointer.arena.has_traces() {
            return;
        }
        #[cfg(all(any(debug_assertions, feature = "tooling"), not(target_arch = "wasm32")))]
        let time = self.input_clock();
        for trace in self.pointer.arena.take_traces() {
            if self.frame.record_events() || self.frame.tracing_channels() {
                crate::runtime::event_log::push(
                    &mut self.events,
                    format!(
                        "arena source={} pointer={} node={:?} recognizer={:?} id={:?} reason={:?}",
                        if trace.mouse { "mouse" } else { "touch" }, trace.pointer, trace.node, trace.kind, trace.id, trace.reason
                    ),
                );
            }
            #[cfg(all(any(debug_assertions, feature = "tooling"), not(target_arch = "wasm32")))]
            if let Some((_, log)) = self.host.inspector.as_mut().and_then(|i| i.gestures.as_mut()) {
                let path = self.tree.node_by_id(trace.node).map(|node| node.path.as_str());
                log.decision(time, trace, path);
            }
        }
    }

    #[cfg(all(any(debug_assertions, feature = "tooling"), not(target_arch = "wasm32")))]
    pub(super) fn inspect_arena_slop(&mut self, mouse: bool, pointer: u64, horizontal: bool) {
        if self.host.inspector.is_none() {
            return;
        }
        let time = self.input_clock();
        if let Some((_, log)) = self.host.inspector.as_mut().and_then(|i| i.gestures.as_mut()) {
            log.slop(time, mouse, pointer, axis(horizontal));
        }
    }

    fn touch_selection_active(&self) -> bool {
        self.edit.selectable.phase.drag_active()
            || self.edit.input_click.captured()
            || self.edit.handle_drag.is_active()
    }

    pub(super) fn begin_touch_arena(&mut self, id: u64, x: f32, y: f32, scroll: Option<NodeId>) {
        let Some(i) = self.primary_target(x, y).or_else(|| self.chain_start(x, y)) else {
            return;
        };
        let target = self.tree.nodes[i].id;
        let direct = self
            .pointer
            .press
            .path()
            .and_then(|path| self.live_index(path))
            .map(|i| self.tree.nodes[i].id);
        let across = self.scroll_at_axis(x, y, true);
        let drags = self.press_drags();
        let drag_axis = self.press_drag_axis();
        let claim_x = (!drags)
            .then(|| self.touch_drag_claim(true, across))
            .flatten();
        let claim_y = (!drags)
            .then(|| self.touch_drag_claim(false, scroll))
            .flatten();
        let selection = self
            .selectable_at(x, y)
            .map(|i| self.tree.nodes[i].id)
            .or(self.touch_selection_active().then_some(target));
        self.pointer.arena.begin_press(id, target);
        for (horizontal, viewport, claim) in [(true, across, claim_x), (false, scroll, claim_y)] {
            if drags
                && drag_axis.is_none_or(|want| want == horizontal)
                && let Some(node) = direct
            {
                self.pointer
                    .arena
                    .add_candidate(id, node, RecognizerKind::Drag(axis(horizontal)));
            }
            if let Some(node) = claim {
                self.pointer
                    .arena
                    .add_candidate(id, node, RecognizerKind::Drag(axis(horizontal)));
            }
            if let Some(node) = viewport {
                self.pointer.arena.add_candidate(
                    id,
                    node,
                    RecognizerKind::Scroll(axis(horizontal)),
                );
            }
        }
        if let Some(node) = selection {
            self.pointer
                .arena
                .add_candidate(id, node, RecognizerKind::TextSelect);
        }
        let mut at = self.chain_start(x, y);
        while let Some(i) = at {
            if self.subtree_exiting(i) || self.subtree_unmounted(i) || !self.allowed(i) {
                break;
            }
            let node = &self.tree.nodes[i];
            if let Some(st) = self.scroll.scrolls.get(&node.id) {
                if st.x.max > 0.0 {
                    self.pointer.arena.add_candidate(
                        id,
                        node.id,
                        RecognizerKind::Scroll(Axis::Horizontal),
                    );
                }
                if st.max > 0.0 {
                    self.pointer.arena.add_candidate(
                        id,
                        node.id,
                        RecognizerKind::Scroll(Axis::Vertical),
                    );
                }
            }
            if node.handlers.on_drag.is_some()
                && let Some(horizontal) = node.handlers.claims_drag_axis
            {
                self.pointer.arena.add_candidate(
                    id,
                    node.id,
                    RecognizerKind::Drag(axis(horizontal)),
                );
            }
            at = node.parent;
        }
        let tree = &self.tree;
        self.pointer.arena.order_candidates(id, |node| arena_depth(tree, node));
        self.pointer.arena.close(id);
    }

    pub(super) fn touch_arena_slop(
        &mut self,
        id: u64,
        origin: (f32, f32),
        horizontal: bool,
        scroll: Option<NodeId>,
    ) -> SlopResolution {
        log_event!(
            self,
            "arena slop pointer={} axis={:?}",
            id,
            axis(horizontal)
        );
        #[cfg(all(any(debug_assertions, feature = "tooling"), not(target_arch = "wasm32")))]
        self.inspect_arena_slop(false, id, horizontal);
        let press_drags = self.press_drags();
        let across = horizontal
            .then(|| self.scroll_at_axis(origin.0, origin.1, true))
            .flatten();
        let scroll = scroll
            .filter(|node| {
                self.tree.node_index.get(node).is_some_and(|&i| {
                    !self.subtree_unmounted(i) && !self.subtree_exiting(i) && self.allowed(i)
                })
            })
            .or_else(|| self.scroll_at_axis(origin.0, origin.1, false));
        let same_axis_scroll = if horizontal { across } else { scroll };
        let drag_axis = self.press_drag_axis();
        let direct = self
            .pointer
            .press
            .path()
            .and_then(|path| self.live_index(path))
            .map(|i| self.tree.nodes[i].id);
        let claim = (!press_drags)
            .then(|| self.touch_drag_claim(horizontal, same_axis_scroll))
            .flatten();
        // A higher-priority viewport uses the same cancellation path as an off-axis drag.
        let yield_to_scroll = press_drags && direct.zip(same_axis_scroll).is_some_and(|(drag, viewport)| {
            let priority = |node| self.tree.node_by_id(node).map_or(0, |n| n.handlers.touch_gesture_priority);
            priority(viewport) > priority(drag)
        });
        let selection = self.touch_selection_active();
        let tracked = self.pointer.arena.contains(id);
        let arena = &mut self.pointer.arena;
        if selection && tracked && arena.accept(id, RecognizerKind::TextSelect) {
            SlopResolution::Selection
        } else if press_drags && !yield_to_scroll && drag_axis.is_none_or(|want| want == horizontal) {
            if !tracked
                || direct.is_some_and(|node| {
                    arena.accept_on(id, RecognizerKind::Drag(axis(horizontal)), Some(node))
                })
            {
                SlopResolution::Drag
            } else {
                SlopResolution::CancelDrag
            }
        } else if press_drags {
            if let Some(node) = same_axis_scroll.filter(|node| {
                !tracked
                    || arena.accept_on(id, RecognizerKind::Scroll(axis(horizontal)), Some(*node))
            }) {
                SlopResolution::Pan {
                    node,
                    horizontal,
                    cancel_drag: true,
                }
            } else {
                SlopResolution::CancelDrag
            }
        } else if let Some(node) = claim.filter(|node| {
            !tracked || arena.accept_on(id, RecognizerKind::Drag(axis(horizontal)), Some(*node))
        }) {
            SlopResolution::Claim { node, horizontal }
        } else if let Some((node, pan_horizontal)) = across
            .map(|node| (node, true))
            .or(scroll.map(|node| (node, false)))
        {
            if !tracked
                || arena.accept_on(id, RecognizerKind::Scroll(axis(pan_horizontal)), Some(node))
            {
                SlopResolution::Pan {
                    node,
                    horizontal: pan_horizontal,
                    cancel_drag: false,
                }
            } else {
                SlopResolution::FreeDrag
            }
        } else {
            if tracked && !arena.accept(id, RecognizerKind::TextSelect) {
                arena.step(ArenaEvent::PointerCancel(id), false);
            }
            SlopResolution::FreeDrag
        }
    }
}
