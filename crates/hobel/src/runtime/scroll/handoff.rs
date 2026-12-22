//! One vertical input owner and a bounded pair of scroll offsets. Parent
//! discovery follows ancestry only, never an unrelated viewport behind a sheet.

use super::*;

impl RuntimeCore {
    pub(in crate::runtime) fn coordinated_parent(&self, inner: NodeId) -> Option<NodeId> {
        let i = self.tree.index_of_id(inner)?;
        let n = &self.tree.nodes[i];
        if !n.scroll_edges.coordinated
            || !self.is_scroll_viewport(i, false)
            || !self.scroll.scrolls.contains_key(&inner)
        {
            return None;
        }
        let mut at = n.parent;
        while let Some(p) = at {
            let parent = &self.tree.nodes[p];
            if parent.scroll.is_some() && parent.scroll_axes.y() {
                return (self.is_scroll_viewport(p, false)
                    && self.scroll.scrolls.contains_key(&parent.id))
                .then_some(parent.id);
            }
            at = parent.parent;
        }
        None
    }

    /// Positive delta moves toward the end. Return actual travel so a fling
    /// can stop when the pair has exhausted its combined range.
    pub(in crate::runtime) fn share_scroll(
        &mut self,
        inner: NodeId,
        outer: NodeId,
        delta: f64,
        source: crate::ScrollSource,
    ) -> f64 {
        let order = if delta > 0.0 {
            [outer, inner]
        } else {
            [inner, outer]
        };
        let mut remaining = delta;
        for id in order {
            let stick = self
                .tree
                .node_by_id(id)
                .and_then(|n| n.scroll)
                .is_some_and(|spec| spec.stick_bottom);
            let Some(st) = self.scroll.scrolls.get_mut(&id) else {
                continue;
            };
            st.fold_slack();
            st.halt();
            st.stretch = Default::default();
            let before = st.offset.clamp(0.0, st.max);
            st.offset = (before + remaining).clamp(0.0, st.max);
            let used = st.offset - before;
            if used != 0.0 {
                remaining -= used;
                st.moved();
                st.note_source(source);
                st.land(stick);
                self.pointer.scroll_cancels_press(&self.tree, id);
            }
        }
        delta - remaining
    }

    /// Only the inner viewport owns the coast clock, including when all
    /// of the current tick goes toward revealing the outer header.
    pub(super) fn share_coast(
        &mut self,
        inner: NodeId,
        outer: NodeId,
        overflow: f64,
        dt: f32,
    ) -> bool {
        let Some(st) = self.scroll.scrolls.get_mut(&inner) else {
            return false;
        };
        st.max = overflow.max(0.0);
        let velocity = st.coast();
        if self.reduced_motion || self.settled || velocity.abs() <= 1.0 {
            st.halt();
            return false;
        }
        let decay = (-SCROLL_DECAY * dt).exp();
        let delta = f64::from(velocity * (1.0 - decay) / SCROLL_DECAY);
        let moved = self.share_scroll(inner, outer, delta, crate::ScrollSource::Momentum);
        let next = velocity * decay;
        if (delta - moved).abs() > 1e-6 || next.abs() <= 1.0 {
            return false;
        }
        if let Some(st) = self.scroll.scrolls.get_mut(&inner) {
            st.mode = st.mode.to_momentum(next);
        }
        true
    }
}

#[cfg(test)]
#[path = "handoff_tests.rs"]
mod tests;
