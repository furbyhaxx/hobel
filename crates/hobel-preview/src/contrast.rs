//! Snapshot contrast in the offscreen renderer's premultiplied sRGB blend space.

use hobel::color::{over, srgb_decode};
use hobel::{Color, ElementBackdrop, ElementInfo};
use serde::{Serialize, Serializer};

type Paint = [f32; 4];
const AA: f32 = 4.5;

/// Effective sRGB colours at the least legible point of a text layout.
#[derive(Serialize)]
pub struct Contrast {
    /// Unrounded WCAG contrast, absent when either colour is unknown.
    pub ratio: Option<f32>,
    /// Composited text colour, serialized as `#rrggbb` or null.
    #[serde(serialize_with = "serialize_color")]
    pub foreground: Option<Color>,
    /// Composited background colour at the same point, serialized as `#rrggbb` or null.
    #[serde(serialize_with = "serialize_color")]
    pub background: Option<Color>,
}

fn hex(color: Color) -> String {
    let mut s = color.hex();
    s.truncate(7);
    s
}

fn serialize_color<S: Serializer>(color: &Option<Color>, serializer: S) -> Result<S::Ok, S::Error> {
    color.map(hex).serialize(serializer)
}

fn opaque([r, g, b, a]: Paint) -> Option<Color> {
    (a >= 1.0).then(|| Color {
        r: srgb_decode(r),
        g: srgb_decode(g),
        b: srgb_decode(b),
        a: 1.0,
    })
}

// Round only the final ratio: intermediate f32 rounding can put 4.5 just below AA.
fn brightness(c: Color) -> f64 {
    0.2126 * f64::from(c.r) + 0.7152 * f64::from(c.g) + 0.0722 * f64::from(c.b) + 0.05
}

impl Contrast {
    fn new(foreground: Option<Color>, background: Option<Color>) -> Self {
        let ratio = foreground.zip(background).map(|(fg, bg)| {
            let (a, b) = (brightness(fg), brightness(bg));
            (a.max(b) / a.min(b)) as f32
        });
        Self {
            ratio,
            foreground,
            background,
        }
    }

    pub(crate) fn issue(&self) -> Option<String> {
        let prefix = match self.ratio {
            Some(ratio) if ratio >= AA => return None,
            Some(ratio) if ratio >= AA - 0.005 => {
                format!("text contrast {ratio}:1 is below {AA}:1")
            }
            Some(ratio) => format!("text contrast {ratio:.2}:1 is below {AA}:1"),
            None => "text contrast unknown".into(),
        };
        let describe = |color: Option<Color>| color.map_or_else(|| "unknown".into(), hex);
        Some(format!(
            "{prefix} (text {}, background {})",
            describe(self.foreground),
            describe(self.background)
        ))
    }
}

/// A uniform undercoat, at most one varying layer, then any uniform overlays.
#[derive(Clone, Copy)]
pub(crate) struct Background<'a> {
    base: Paint,
    gradient: Option<&'a ElementInfo>,
    overlay: Paint,
}

fn opacity(node: &ElementInfo) -> f32 {
    node.opacity * node.layer_opacity
}

fn flatten_sheen(node: &ElementInfo) -> bool {
    matches!(node.backdrop, ElementBackdrop::Vertical(_))
        && node.fill.a >= 1.0
        && opacity(node) < 1.0
}

impl<'a> Background<'a> {
    pub(crate) fn clear(base: Paint) -> Self {
        Self {
            base,
            gradient: None,
            overlay: [0.0; 4],
        }
    }

    pub(crate) fn paint(mut self, node: &'a ElementInfo) -> Self {
        let alpha = opacity(node);
        if node.backdrop_blur > 0.0 {
            self = Self::clear([0.0; 4]);
        }
        let fill = if flatten_sheen(node) {
            [0.0; 4]
        } else {
            node.fill.premul_srgb(alpha)
        };
        if fill[3] >= 1.0 || self.gradient.is_none() {
            self = Self::clear(over(fill, self.base));
        } else {
            self.overlay = over(fill, self.overlay);
        }
        let stops: &[_] = match &node.backdrop {
            ElementBackdrop::Plain => return self,
            ElementBackdrop::Unknown => return Self::clear([0.0; 4]),
            ElementBackdrop::Vertical(stops) => stops,
            ElementBackdrop::Linear { stops, .. } | ElementBackdrop::Radial { stops, .. } => stops,
        };
        if self.gradient.is_some() {
            self = Self::clear([0.0; 4]);
        }
        if self.base[3] < 1.0 && (alpha < 1.0 || stops.iter().any(|(_, c)| c.a < 1.0)) {
            return Self::clear([0.0; 4]);
        }
        self.gradient = Some(node);
        self
    }

    pub(crate) fn contrast(self, node: &ElementInfo) -> Option<Contrast> {
        if node.text.as_deref()?.trim().is_empty() || opacity(node) == 0.0 {
            return None;
        }
        let ink = node
            .text_color
            .filter(|_| !node.complex_ink)
            .map(|c| c.premul_srgb(opacity(node)));
        let Some(layer) = self.gradient else {
            return Some(Contrast::new(
                ink.and_then(|c| opaque(over(c, self.base))),
                opaque(self.base),
            ));
        };
        let unresolved = || Contrast::new(ink.and_then(opaque), None);
        let (Some(ink), Some(bounds)) = (ink, node.text_rect) else {
            return Some(unresolved());
        };
        let Some((stops, lo, hi)) = interval(layer, bounds, node.visible) else {
            return Some(unresolved());
        };
        let paint = |c: Color| {
            let stop = if flatten_sheen(layer) {
                over(c.premul_srgb(1.0), layer.fill.premul_srgb(1.0)).map(|v| v * opacity(layer))
            } else {
                c.premul_srgb(opacity(layer))
            };
            over(self.overlay, over(stop, self.base))
        };
        let mut best = None;
        for pair in stops.windows(2) {
            let [(a, x), (b, y)] = [pair[0], pair[1]];
            if b < lo || a > hi {
                continue;
            }
            let (left, right) = (paint(x), paint(y));
            if a == b {
                consider(&mut best, ink, left);
                consider(&mut best, ink, right);
            } else {
                let at = |t: f32| mix(left, right, ((t - a) / (b - a)).clamp(0.0, 1.0));
                worst(&mut best, ink, at(lo), at(hi), 0);
            }
        }
        Some(best.unwrap_or_else(unresolved))
    }
}

type Interval<'a> = (&'a [(f32, Color)], f32, f32);

fn interval(
    layer: &ElementInfo,
    [x, y, w, h]: [f32; 4],
    [vx, vy, vw, vh]: [f32; 4],
) -> Option<Interval<'_>> {
    let [ox, oy, width, height] = layer.rect;
    let (x0, x1) = (x.max(vx) - ox, (x + w).min(vx + vw) - ox);
    let (y0, y1) = (y.max(vy) - oy, (y + h).min(vy + vh) - oy);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (stops, lo, hi): Interval<'_> = match &layer.backdrop {
        ElementBackdrop::Vertical(stops) => (stops, y0 / height, y1 / height),
        ElementBackdrop::Linear { angle, stops } => {
            let (dx, cos) = angle.sin_cos();
            let dy = -cos;
            let span = dx.abs() * width + dy.abs() * height;
            let mid = 0.5 + (dx * (x0 + x1 - width) + dy * (y0 + y1 - height)) / (2.0 * span);
            let reach = (dx.abs() * (x1 - x0) + dy.abs() * (y1 - y0)) / (2.0 * span);
            (stops, mid - reach, mid + reach)
        }
        ElementBackdrop::Radial {
            center,
            radius,
            stops,
        } => {
            let (cx, cy) = (center[0] * width, center[1] * height);
            let distance = |x: f32, y: f32| (x / radius[0]).hypot(y / radius[1]) / layer.scale;
            let lo = distance(cx - cx.clamp(x0, x1), cy - cy.clamp(y0, y1));
            let hi = distance(
                (cx - x0).abs().max((cx - x1).abs()),
                (cy - y0).abs().max((cy - y1).abs()),
            );
            (stops, lo, hi)
        }
        _ => return None,
    };
    Some((stops, lo.clamp(0.0, 1.0), hi.clamp(0.0, 1.0)))
}

fn mix(a: Paint, b: Paint, t: f32) -> Paint {
    std::array::from_fn(|i| a[i] + t * (b[i] - a[i]))
}

fn consider(best: &mut Option<Contrast>, ink: Paint, bg: Paint) {
    let pair = Contrast::new(opaque(over(ink, bg)), opaque(bg));
    if best.as_ref().is_none_or(|old| pair.ratio < old.ratio) {
        *best = Some(pair);
    }
}

// Each composited channel is affine within a stop interval. Its endpoint range bounds
// luminance even when the darkest colour or a contrast crossing lies between stops.
fn worst(best: &mut Option<Contrast>, ink: Paint, a: Paint, b: Paint, depth: u8) {
    consider(best, ink, a);
    consider(best, ink, b);
    let Some(ratio) = best.as_ref().and_then(|p| p.ratio) else {
        return;
    };
    if depth == 16 || ratio == 1.0 || a == b {
        return;
    }
    let low = std::array::from_fn(|i| a[i].min(b[i]));
    let high = std::array::from_fn(|i| a[i].max(b[i]));
    let lum = |c| opaque(c).map_or(0.0, brightness);
    let bound = (lum(over(ink, low)) / lum(high)).max(lum(low) / lum(over(ink, high))) as f32;
    if bound >= ratio || (bound >= AA || ratio < AA) && ratio - bound < 0.00001 {
        return;
    }
    let mid = mix(a, b, 0.5);
    worst(best, ink, a, mid, depth + 1);
    worst(best, ink, mid, b, depth + 1);
}

#[cfg(test)]
#[path = "contrast_tests.rs"]
mod tests;
