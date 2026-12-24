//! Presented paint and text geometry for element inspection.

use super::commit::text_layout::{text_x, text_y};
use super::*;
use crate::el::GradientGeometry;

/// Paint above the solid fill and below the element's text and children.
#[derive(Clone, Debug, Default)]
pub enum ElementBackdrop {
    /// Nothing over the fill.
    #[default]
    Plain,
    /// A two-stop sheen. With an opaque fill the renderer fades the pair as a unit.
    Vertical([(f32, Color); 2]),
    /// Presented gradient with a CSS angle in radians and normalized stops.
    Linear {
        angle: f32,
        stops: Vec<(f32, Color)>,
    },
    /// Presented gradient with a relative centre and radii in local points.
    Radial {
        center: [f32; 2],
        radius: [f32; 2],
        stops: Vec<(f32, Color)>,
    },
    /// Image, shader or other paint not described by a single gradient.
    Unknown,
}

impl RuntimeCore {
    pub(super) fn element_backdrop(&self, n: &Node) -> ElementBackdrop {
        let v = &n.vis;
        if v.pixels.is_some()
            || v.surface.is_some()
            || v.has_shape()
            || v.grid.is_some()
            || v.effect.is_some()
            || v.shader.is_some()
            || (v.gradient.is_some() && v.radial.is_some())
        {
            return ElementBackdrop::Unknown;
        }
        if let Some(g) = &v.radial {
            let stops = || {
                g.stops
                    .iter()
                    .enumerate()
                    .map(|(i, &(t, c))| (t, P_RADIAL.get(i).map_or(c, |&p| self.color(n.id, p, c))))
                    .collect()
            };
            return match g.geometry {
                GradientGeometry::Linear { angle } => ElementBackdrop::Linear {
                    angle,
                    stops: stops(),
                },
                GradientGeometry::Radial { center, radius } => ElementBackdrop::Radial {
                    center,
                    radius,
                    stops: stops(),
                },
                GradientGeometry::Conic { .. } => ElementBackdrop::Unknown,
            };
        }
        if let Some(g) = &v.gradient {
            return ElementBackdrop::Vertical([
                (0.0, self.color(n.id, P_GRADIENT[0], g[0])),
                (1.0, self.color(n.id, P_GRADIENT[1], g[1])),
            ]);
        }
        ElementBackdrop::Plain
    }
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

    pub(super) fn inspected_text_rect(
        &self,
        rect: [f32; 4],
        [w, h]: [f32; 2],
        k: f32,
    ) -> Option<[f32; 4]> {
        let spec = self.text.as_deref()?;
        let flow = self.text_layout.as_ref()?.view().flow();
        let [left, top, right, bottom] = self.inset.map(|v| v * k);
        let x = text_x(spec, rect[0] + left, rect[0] + rect[2] - right, w * k, flow);
        let y = text_y(spec, rect[1] + top, rect[1] + rect[3] - bottom, h * k);
        Some([x, y, w * k, h * k])
    }
}
