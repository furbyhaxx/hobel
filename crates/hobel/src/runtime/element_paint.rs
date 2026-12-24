//! Presented paint and text geometry for element inspection.

use super::*;

/// Inspection-only replacements for text ink during offscreen contrast measurement.
#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
#[non_exhaustive]
pub enum TextInspection {
    /// Leave the actual background and any covering layers in place.
    Background,
    /// Paint the layout rectangle at full glyph coverage.
    Ink,
    /// Substitute contrasting ink to distinguish covered pixels from matching colours.
    Marker,
}

/// Geometry of one marker probe in the prepared frame.
#[derive(Clone, Copy, Debug, Default)]
#[doc(hidden)]
pub struct InspectedInk {
    /// Clipped left, top, right and bottom edges in device pixels.
    pub bounds: [f32; 4],
    /// Order in which text was drawn, starting at zero.
    pub order: usize,
    /// Whether a later backdrop blur overlaps the probe.
    pub blurred: bool,
}

impl Node {
    pub(super) fn inspected_text_size(&self, s: f32) -> Option<[f32; 2]> {
        let spec = self.text.as_deref()?;
        if let (Some(r), Some((_, at))) = (&self.run_layout, &spec.cold.advance_in)
            && let Some(w) = r.advance(*at, s)
        {
            return Some([
                w,
                crate::text::spec_height(&r.layout, spec.style, s, spec.exact_lines) / s,
            ]);
        }
        let l = self.text_layout.as_ref()?.view();
        // Parley shapes an empty string as a synthetic space to hold line metrics.
        let w = if spec.content.is_empty() && spec.cold.inline_boxes.is_empty() {
            0.0
        } else {
            text_width(if spec.wrap { l.width() } else { l.full_width() }) / s
        };
        Some([w, l.spec_height(spec.style, s, spec.exact_lines) / s])
    }
}
