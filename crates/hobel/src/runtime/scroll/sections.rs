//! Mixed section headers paint after rows. Resolve each active header once
//! before the rows so painting, hits and inspection share its presented edge.
use super::*;
use crate::el::{SectionHeader, StickyEdge};
use crate::machine::Effects;

#[derive(Default)]
pub(in crate::runtime) struct Bands {
    active: HashMap<usize, Band>,
    previous: HashMap<NodeId, State>,
}

#[derive(Clone, Copy)]
pub(in crate::runtime) struct Band {
    id: NodeId,
    state: State,
    pub(in crate::runtime) header: usize,
    pub(in crate::runtime) bottom_px: f32,
    pub(in crate::runtime) overlap: f32,
    pub(in crate::runtime) shift: f32,
}

impl Bands {
    pub(in crate::runtime) fn begin_frame(&mut self) {
        self.previous.clear();
        for (_, b) in self.active.drain() {
            if matches!(b.state, State::Floating { .. }) {
                self.previous.insert(b.id, b.state);
            }
        }
    }

    pub(in crate::runtime) fn band(&self, list: usize) -> Option<Band> {
        self.active.get(&list).copied()
    }
}

#[derive(Clone, Copy, Default)]
enum State {
    #[default]
    Natural,
    Floating {
        last: f32,
        visible: f32,
    },
}

struct Event {
    mode: SectionHeader,
    // Distance scrolled past the natural header top.
    travel: f32,
    height: f32,
    min: f32,
}

struct Shift(f32);

fn step(state: &mut State, event: Event) -> Effects<Shift> {
    let Event {
        mode,
        travel,
        height,
        min,
    } = event;
    let natural = (height - travel).max(min);
    let visible = match mode {
        SectionHeader::Pinned => {
            *state = State::Natural;
            natural
        }
        SectionHeader::Floating => {
            let visible = match *state {
                State::Natural => natural,
                State::Floating { last, visible } => {
                    (visible + (last - travel)).clamp(natural, height)
                }
            };
            *state = State::Floating {
                last: travel,
                visible,
            };
            visible
        }
    };
    Effects::one(Shift((travel - (height - visible)).max(0.0)))
}

impl RuntimeCore {
    pub(in crate::runtime) fn prepare_section_band(&mut self, list: usize, scale: f32) {
        if !self
            .commit
            .virtuals
            .get(&self.tree.nodes[list].path)
            .is_some_and(|v| v.sticky_headers.is_some())
        {
            return;
        }
        let inh = self.paint.inh_scratch[list];
        // The tree contains only the mounted rows, including the out-of-window
        // header. No lookup or scan of the unmounted source is needed.
        for h in list + 1..self.tree.nodes.len() {
            let n = &self.tree.nodes[h];
            if n.parent < Some(list) {
                break;
            }
            if n.parent != Some(list) {
                continue;
            }
            let Some(mode) = n.sticky.as_ref().and_then(|s| s.section) else {
                continue;
            };
            let Some((StickyEdge::Top, inset, tail)) = self.sticky_of(h) else {
                continue;
            };
            let (frame, Some(_)) = self.sticky_frame_of(h, StickyEdge::Top) else {
                continue;
            };
            if frame[3] <= frame[0] {
                continue;
            }
            let Some(p) = self.scene.presented(n.id) else {
                continue;
            };
            let off = self
                .scene
                .get(n.id, prop::OFFSET)
                .unwrap_or(hobel_motion::Vec2::ZERO);
            let top = p.rect.y - off.y + inh.dy + self.paint.row_dy[h];
            let height = if self.paint.row_h[h] >= 0.0 {
                self.paint.row_h[h]
            } else {
                p.rect.h
            };
            let edge = if tail { frame[0] } else { frame[0] + inset };
            if top > edge || height <= 0.0 {
                continue;
            }
            let mut state = self
                .scroll
                .sections
                .previous
                .get(&n.id)
                .copied()
                .unwrap_or_default();
            let event = Event {
                mode,
                travel: edge - top,
                height,
                min: if tail {
                    inset.clamp(0.0, height)
                } else {
                    height
                },
            };
            let Some(Shift(desired)) = step(&mut state, event).into_iter().next() else {
                continue;
            };
            let shift = desired.min((frame[3] - top - height).max(0.0));
            let cold = self.paint.inh_cold_of(&inh);
            let bottom = cold.anchor_to[1] + (top + shift + height - cold.anchor[1]) * inh.scale;
            let mut bottom_px = bottom * scale;
            if !inh.snap_off()
                && !n.vis_flags.no_pixel_snap()
                && inh.turn == 0
                && p.transform.rotate == 0.0
                && (inh.scale - 1.0).abs() <= 1e-5
            {
                bottom_px = bottom_px.round();
            }
            self.scroll.sections.active.insert(
                list,
                Band {
                    id: n.id,
                    header: h,
                    state,
                    bottom_px,
                    overlap: (top + shift + height - frame[0]).max(0.0),
                    shift,
                },
            );
            return;
        }
    }

    pub(in crate::runtime) fn section_screen_clip(&self, i: usize) -> [f32; 4] {
        let n = &self.tree.nodes[i];
        let mut clip = self.screen_clip_of_parent(n.parent);
        if let Some(b) = n
            .parent
            .and_then(|parent| self.scroll.sections.band(parent))
            && n.sticky.as_ref().and_then(|s| s.section).is_none()
        {
            clip[1] = clip[1].max(b.bottom_px);
        }
        clip
    }
}

#[cfg(test)]
#[path = "sections_tests.rs"]
mod tests;
