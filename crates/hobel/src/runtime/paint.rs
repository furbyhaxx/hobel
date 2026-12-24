//! Paint pass, reuse cache, pixel snapping, layer caches, text/shape/border/shadow/band painting
//! and retained paint state.
use super::*;

impl<S: 'static> Runtime<S> {
    /// Repaint the current poses without advancing clocks, layout or application state.
    /// Only for disposable offscreen runtimes: replaces the prepared frame.
    #[doc(hidden)]
    pub fn inspect_text_paint(&mut self, mode: TextInspection) {
        let core = self.core_mut();
        core.paint.text_inspection = Some(mode);
        core.paint.keep.off_once = true;
        core.build();
        core.paint.keep.off_once = true;
        core.paint.text_inspection = None;
    }
}

pub(super) mod bands;
pub(super) mod blend;
pub(super) mod border;
pub(super) mod build;
pub(crate) use build::subtree::SubtreeCapture;
pub(super) mod cache_layer;
pub(super) mod content;
pub(super) mod exit_mask;
pub(super) mod grid;
pub(super) mod helpers;
pub(super) mod inh;
pub(super) mod keep;
pub(super) mod pixel_snap;
pub(super) mod quads;
pub(super) mod raster_check;
pub(super) mod shadow;
mod shader_occlusion;
pub(super) mod shape;
pub(super) mod slots;
pub(super) mod soft_edges;
pub(super) mod state;
pub(super) mod text_flights;
pub(super) mod tracks;
pub(super) mod web_frame;
pub(super) mod web_image;

#[cfg(test)]
mod rigid_snap_tests;
