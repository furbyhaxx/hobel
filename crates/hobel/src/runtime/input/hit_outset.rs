//! `El::hit_outset`: the areas elements add past their boxes, how a point is ranked against
//! the frame's other hits, and the bounds assistive technology is told.
use super::hit::HitState;
use super::*;

impl HitState {
    #[inline]
    pub(in crate::runtime) fn has_outset_hits(&self) -> bool { !self.outset_hits.is_empty() }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    #[inline]
    pub(in crate::runtime) fn outset_hits(&self) -> &[(NodeId, [f32; 4], usize)] { &self.outset_hits }

    /// During `build`: node `id`'s hit area reaches over `rect` (points, x0 y0 x1 y1) past its
    /// box, after the first `seq` hits.
    #[inline]
    pub(in crate::runtime) fn push_outset_hit(&mut self, id: NodeId, rect: [f32; 4], seq: usize) {
        if rect[2] > rect[0] && rect[3] > rect[1] {
            self.outset_hits.push((id, rect, seq));
        }
    }
}

impl RuntimeCore {
    /// How far node `i`'s `El::hit_outset` reaches past its box, in window points `[left, top,
    /// right, bottom]`: its own widths, scaled as the node draws. `None` without one.
    pub(crate) fn drawn_outset(&self, i: usize) -> Option<[f32; 4]> {
        let o = self.tree.nodes[i].focus.get()?.hit_outset;
        if o == [0.0; 4] { return None; }
        let k = self.paint.drawn_scale.get(i).copied().unwrap_or(1.0);
        Some(o.map(|v| v * k))
    }

    /// Node `i`'s box as drawn (points, x y w h) with its `El::hit_outset` added: where a touch
    /// lands on it, which is what assistive technology is told its bounds are.
    pub(crate) fn hit_box(&self, i: usize) -> [f32; 4] {
        let r = self.paint.drawn[i];
        self.drawn_outset(i).map_or(r, |o| [r[0] - o[0], r[1] - o[1], r[2] + o[0] + o[2], r[3] + o[1] + o[3]])
    }

    /// `rect_pt`, a box in window points, with `outset` (as `drawn_outset`) added and cut to
    /// `clip` (window pixels), what its ancestors show of it.
    pub(super) fn outset_area(&self, rect_pt: [f32; 4], outset: [f32; 4], clip: Option<[f32; 4]>) -> [f32; 4] {
        let area = [rect_pt[0] - outset[0], rect_pt[1] - outset[1], rect_pt[2] + outset[2], rect_pt[3] + outset[3]];
        let Some(c) = clip else { return area };
        let s = self.env.scale;
        [area[0].max(c[0] / s), area[1].max(c[1] / s), area[2].min(c[2] / s), area[3].min(c[3] / s)]
    }

    /// [`HitState::find_hit`] over the whole frame's hits: the areas `El::hit_outset` adds count
    /// too, which no list but this one knows how to rank.
    ///
    /// The topmost own box that `f` takes is the first answer. An outset area is painted at the
    /// place its element's own hits start, and takes the point from that answer only if the answer
    /// was painted before it and is one of its element's ancestors (an element's control inside
    /// its row still wins on the control's reach), and where several outsets reach the point the
    /// one painted last goes first. Another element's own box, whether above or beneath, never
    /// yields to an outset.
    #[inline]
    pub(in crate::runtime) fn find_hit<T>(&self, f: impl FnMut(NodeId, [f32; 4]) -> Option<T>) -> Option<T> {
        if self.hit.has_outset_hits() { self.find_hit_outset(f) } else { self.hit.find_hit(f) }
    }

    #[inline(never)]
    fn find_hit_outset<T>(&self, mut f: impl FnMut(NodeId, [f32; 4]) -> Option<T>) -> Option<T> {
        let hits = &self.hit.hits;
        let mut own = None;
        for k in (0..hits.len()).rev() {
            let (id, r) = hits[k];
            if let Some(found) = f(id, r) {
                own = Some((k, id, found));
                break;
            }
        }
        for &(id, r, seq) in self.hit.outset_hits.iter().rev() {
            if let Some((k, top, _)) = &own {
                if *k >= seq { break; }
                let holds = self.tree.node_index.get(top).zip(self.tree.node_index.get(&id)).is_some_and(|(&t, &e)| self.node_holds(t, e));
                if !holds { continue; }
            }
            if let Some(found) = f(id, r) { return Some(found); }
        }
        own.map(|(_, _, found)| found)
    }

    /// The node of the topmost hit rect at (x, y), whatever its state: [`Self::find_hit`] for a
    /// press, a long press or a drag.
    #[inline]
    pub(in crate::runtime) fn top_hit_id(&self, x: f32, y: f32) -> Option<NodeId> {
        self.find_hit(|id, r| self.hit_contains(id, r, x, y).then_some(id))
    }
}
