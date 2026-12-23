//! Per-frame collection of mounted `El::web_frame` elements in CSS pixels: where each page goes,
//! and whether an app overlay covers it or a modal elsewhere takes its input.
use std::sync::Arc;

use hobel_motion::NodeId;

use super::web_image::WebBoxInput;
use super::*;
use crate::el::{WebFrameDraw, WebFrameState};

/// Mounted web frames and this frame's draws, owned by `PaintState`.
#[derive(Default)]
pub(crate) struct WebFrames {
    /// This frame's draws: the shown frames in paint order, then the mounted ones out of view.
    draws: Vec<WebFrameDraw>,
    /// The previous frame's draws, for the box an out-of-view frame keeps.
    last: Vec<WebFrameDraw>,
    /// Ids of the mounted `El::web_frame` nodes, in tree order.
    mounted: Vec<NodeId>,
    /// Commit generation and node count `mounted` was scanned at.
    scanned: Option<(u64, usize)>,
}

impl WebFrames {
    pub(crate) fn draws(&self) -> &[WebFrameDraw] {
        &self.draws
    }

    /// Starts a paint walk: this frame's draws start empty.
    pub(super) fn begin(&mut self) {
        if self.draws.is_empty() && self.last.is_empty() {
            return;
        }
        std::mem::swap(&mut self.draws, &mut self.last);
        self.draws.clear();
    }

    /// The number of draws, for a walk that must leave them as they were.
    pub(super) fn len(&self) -> usize {
        self.draws.len()
    }

    pub(super) fn truncate(&mut self, len: usize) {
        self.draws.truncate(len);
    }

    pub(super) fn shrink(&mut self) {
        self.draws.shrink_to(4);
        self.last.shrink_to(4);
    }
}

impl RuntimeCore {
    pub(super) fn record_web_frame(&mut self, i: usize, input: WebBoxInput) {
        let Some(spec) = self.tree.nodes[i]
            .vis
            .cold
            .get()
            .and_then(|c| c.web_frame.clone())
        else {
            return;
        };
        let Some(b) = self.web_box(i, input) else {
            return;
        };
        let (clip, clip_radii) = match b.rounded_clips.last() {
            Some(rc) => {
                let cut = b.clip.map_or(rc.rect, |c| intersect_box(c, rc.rect));
                (
                    Some(cut),
                    if same_rect(cut, rc.rect) {
                        rc.radii
                    } else {
                        [0.0; 4]
                    },
                )
            }
            None => (b.clip, [0.0; 4]),
        };
        self.paint.web_frames.draws.push(WebFrameDraw {
            id: self.tree.nodes[i].id,
            url: Arc::clone(&spec.url),
            sandbox: spec.sandbox,
            title: spec.title.clone(),
            state: WebFrameState::Shown,
            rect: b.rect,
            radii: b.radii,
            clip,
            clip_radii,
            opacity: b.opacity,
            transform: b.transform,
        });
    }

    /// Ends a paint walk: adds the mounted frames the walk didn't show, and marks shown frames an
    /// overlay covers or a modal elsewhere makes inert.
    pub(super) fn finish_web_frames(&mut self) {
        let generation = (self.commit.commit_gen(), self.tree.nodes.len());
        if self.paint.web_frames.scanned != Some(generation) {
            self.paint.web_frames.scanned = Some(generation);
            let mounted = &mut self.paint.web_frames.mounted;
            mounted.clear();
            mounted.extend(
                self.tree
                    .nodes
                    .iter()
                    .filter(|n| n.vis.cold.get().is_some_and(|c| c.web_frame.is_some()))
                    .map(|n| n.id),
            );
        }
        if self.paint.web_frames.mounted.is_empty() {
            self.paint.web_frames.draws.clear();
            self.paint.web_frames.last.clear();
            return;
        }
        let mut frames = std::mem::take(&mut self.paint.web_frames);
        frames.draws.retain(|d| frames.mounted.contains(&d.id));
        for d in &mut frames.draws {
            let Some(fi) = self.tree.index_of_id(d.id) else {
                continue;
            };
            let visible = d.clip.unwrap_or(d.rect);
            d.state = if self.web_frame_covered(fi, visible) {
                WebFrameState::Covered
            } else if !self.allowed(fi) {
                WebFrameState::Inert
            } else {
                WebFrameState::Shown
            };
        }
        for &id in &frames.mounted {
            if frames.draws.iter().any(|d| d.id == id) {
                continue;
            }
            let Some(spec) = self
                .tree
                .node_by_id(id)
                .and_then(|n| n.vis.cold.get())
                .and_then(|c| c.web_frame.clone())
            else {
                continue;
            };
            let kept = frames.last.iter().find(|d| d.id == id);
            frames.draws.push(WebFrameDraw {
                id,
                url: Arc::clone(&spec.url),
                sandbox: spec.sandbox,
                title: spec.title.clone(),
                state: WebFrameState::OutOfView,
                rect: kept.map_or([0.0; 4], |d| d.rect),
                radii: kept.map_or([0.0; 4], |d| d.radii),
                clip: None,
                clip_radii: [0.0; 4],
                opacity: 1.0,
                transform: None,
            });
        }
        self.paint.web_frames = frames;
    }

    /// Whether an app overlay painted above frame `fi` lies over its `visible` CSS box: an
    /// anchored overlay, a raised panel or a modal surface that intersects it, or a later filled
    /// layer (a dialog's scrim) that covers all of it. A frame inside an overlay counts only the
    /// overlays after it.
    fn web_frame_covered(&self, fi: usize, visible: [f32; 4]) -> bool {
        let nodes = &self.tree.nodes;
        let end = self.tree.subtree_end(fi);
        let z = self.zoom();
        let doc_y = self.page_offset() * z;
        let modals = self
            .kbd
            .modal_scope
            .as_ref()
            .map_or(&[][..], |m| &m.layers[..]);
        let is_lifted = |j: usize| {
            nodes[j].above.is_some()
                || nodes[j].vis_flags.raise()
                || modals.iter().any(|l| l.index == j)
        };
        let in_lifted =
            std::iter::successors(nodes[fi].parent, |&p| nodes[p].parent).any(is_lifted);
        (0..nodes.len()).any(|j| {
            if (fi..=end).contains(&j) || (j < fi && (in_lifted || self.tree.is_descendant(fi, j)))
            {
                return false;
            }
            let n = &nodes[j];
            let lifted = is_lifted(j);
            let filled = j > end && (n.vis.fill.a > 0.01 || n.vis.gradient.is_some());
            if (!lifted && !filled) || self.scene.presented(n.id).is_none() {
                return false;
            }
            let d = self.paint.drawn[j];
            let r = [d[0] * z, d[1] * z + doc_y, d[2] * z, d[3] * z];
            let hit = if lifted {
                overlaps(r, visible)
            } else {
                contains(r, visible)
            };
            hit && std::iter::successors(Some(j), |&p| nodes[p].parent)
                .all(|p| nodes[p].vis.opacity > 0.001)
        })
    }
}

fn same_rect(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.5)
}

fn intersect_box(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let x = a[0].max(b[0]);
    let y = a[1].max(b[1]);
    [
        x,
        y,
        ((a[0] + a[2]).min(b[0] + b[2]) - x).max(0.0),
        ((a[1] + a[3]).min(b[1] + b[3]) - y).max(0.0),
    ]
}

fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[2] > 0.0
        && a[3] > 0.0
        && a[0] < b[0] + b[2]
        && b[0] < a[0] + a[2]
        && a[1] < b[1] + b[3]
        && b[1] < a[1] + a[3]
}

fn contains(outer: [f32; 4], inner: [f32; 4]) -> bool {
    outer[0] <= inner[0] + 0.5
        && outer[1] <= inner[1] + 0.5
        && outer[0] + outer[2] >= inner[0] + inner[2] - 0.5
        && outer[1] + outer[3] >= inner[1] + inner[3] - 0.5
}

#[cfg(test)]
#[path = "web_frame_tests.rs"]
mod tests;
