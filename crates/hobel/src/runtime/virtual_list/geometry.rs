//! Section geometry is derived on demand from the same row index used for
//! measurement. There is no secondary layout pass or per-frame section scan.
use super::*;
use crate::el::virtual_list::VirtualList;
use std::ops::Range;

/// A snapshot of one [`El::virtual_sections`] section in logical points.
/// Unmeasured rows use the stack's estimate. Extents include internal gaps
/// but exclude the space between sections.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct SectionGeometry {
    /// Total height, including unmounted rows.
    pub scroll_extent: f32,
    /// Height visible in the list's own viewport after sticky overlap.
    pub visible_extent: f32,
    /// Height of all mounted rows in the section, including overscan.
    pub cache_extent: f32,
    /// Top strip reserved by a pinned header, zero for the header itself.
    pub overlap: f32,
    /// Half-open section-local row indices. Grid rows count once per line.
    pub mounted_range: Range<usize>,
}

struct ViewportSlice {
    scroll_offset: f32,
    viewport_extent: f32,
    preceding_overlap: f32,
    mounted: Range<usize>,
}

impl ViewportSlice {
    fn geometry(&self, list: &VirtualList, rows: Range<usize>, pinned: bool) -> SectionGeometry {
        let span = |r: Range<usize>| {
            if r.is_empty() {
                0.0
            } else {
                (list.row_end(r.end) - list.prefix(r.start)).max(0.0)
            }
        };
        let scroll_extent = span(rows.clone());
        let mounted = if pinned {
            rows.clone()
        } else {
            self.mounted.start.clamp(rows.start, rows.end)
                ..self.mounted.end.clamp(rows.start, rows.end)
        };
        let overlap = self.preceding_overlap.min(self.viewport_extent);
        let top = list.pad_top + list.prefix(rows.start) - self.scroll_offset;
        let visible_extent = if pinned {
            overlap.min(scroll_extent)
        } else {
            ((top + scroll_extent).min(self.viewport_extent) - top.max(overlap)).max(0.0)
        };
        SectionGeometry {
            scroll_extent,
            visible_extent,
            cache_extent: span(mounted.clone()),
            overlap: if pinned { 0.0 } else { overlap },
            mounted_range: mounted.start - rows.start..mounted.end - rows.start,
        }
    }
}

impl<S: 'static> Runtime<S> {
    /// Read the last frame's logical geometry for a zero-based section,
    /// including empty sections. Use the mixed stack's key or full path,
    /// not the surrounding viewport's key. Returns `None` for an unknown
    /// stack or out-of-bounds index. Does not call any row builder.
    pub fn section_geometry(&self, key: &str, section: usize) -> Option<SectionGeometry> {
        let rt = self.core();
        let i = rt
            .tree
            .nodes
            .iter()
            .position(|n| n.virtual_list && n.named(key))?;
        let list = rt.commit.virtuals.get(&rt.tree.nodes[i].path)?;
        let ends = list.section_ends.as_ref()?;
        let end = *ends.get(section)?;
        let start = if section == 0 { 0 } else { ends[section - 1] };
        let id = rt.tree.id_of_path(&list.scroll_path)?;
        let st = rt.scroll.scrolls.get(&id)?;
        let offset = match st.drawn {
            PixelHold::Unseen => st.offset as f32 + st.slack.height(),
            drawn => drawn.y(),
        };
        let band = rt.scroll.sections.band(i);
        let pinned = band.is_some_and(|b| {
            rt.tree
                .nodes
                .get(b.header)
                .and_then(|n| n.key.as_deref())
                .and_then(|k| list.index_of(k))
                .is_some_and(|n| (start..end).contains(&n))
        });
        let slice = ViewportSlice {
            scroll_offset: offset - list.top,
            viewport_extent: list.viewport,
            preceding_overlap: band.map_or(0.0, |b| b.overlap),
            mounted: list.range.clone(),
        };
        Some(slice.geometry(list, start..end, pinned))
    }
}
