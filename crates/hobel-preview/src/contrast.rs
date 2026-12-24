//! Snapshot contrast in the offscreen renderer's premultiplied sRGB blend space.

use hobel::color::srgb_decode;
use hobel::{Color, ElementInfo};
use serde::{Serialize, Serializer};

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

fn opaque(pixel: &[u8]) -> Option<Color> {
    static LINEAR: std::sync::LazyLock<[f32; 256]> =
        std::sync::LazyLock::new(|| std::array::from_fn(|v| srgb_decode(v as f32 / 255.0)));
    let channel = |v: u8| LINEAR[usize::from(v)];
    (pixel[3] == 255).then(|| Color {
        r: channel(pixel[0]),
        g: channel(pixel[1]),
        b: channel(pixel[2]),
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
            Some(ratio) if self.foreground == self.background => {
                format!("text contrast {ratio:.2}:1: text cannot be seen against this background")
            }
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

pub(crate) struct Samples {
    width: usize,
    height: usize,
    marker: Vec<u8>,
    background: Vec<u8>,
    ink: Vec<u8>,
    ranks: std::collections::BinaryHeap<(u32, usize)>,
}

impl Samples {
    pub(crate) fn capture<S: 'static>(
        gpu: &hobel::render::Gpu,
        renderer: &mut hobel::render::Renderer,
        target: &hobel::render::Offscreen,
        rt: &mut hobel::Runtime<S>,
    ) -> Self {
        let mut paint = |mode| {
            rt.inspect_text_paint(mode);
            renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, target, rt);
            target.read(&gpu.device)
        };
        let background = paint(hobel::TextInspection::Background);
        let ink = paint(hobel::TextInspection::Ink);
        let marker = paint(hobel::TextInspection::Marker);
        Self::new(target.width, target.height, background, ink, marker)
    }

    fn new(width: u32, height: u32, background: Vec<u8>, ink: Vec<u8>, marker: Vec<u8>) -> Self {
        Self {
            width: width as usize,
            height: height as usize,
            marker,
            background,
            ink,
            ranks: std::collections::BinaryHeap::new(),
        }
    }

    fn pair(&self, offset: usize) -> Contrast {
        Contrast::new(
            opaque(&self.ink[offset..]),
            opaque(&self.background[offset..]),
        )
    }

    pub(crate) fn measure(&mut self, nodes: &[ElementInfo]) -> Vec<Option<Contrast>> {
        let mut labels: Vec<_> = nodes
            .iter()
            .enumerate()
            .filter_map(|(i, node)| node.inspected_ink.map(|ink| (ink.order, i)))
            .collect();
        labels.sort_unstable();
        let mut results: Vec<_> = (0..nodes.len()).map(|_| None).collect();
        // A marker pixel belongs only to the last label drawn there.
        let mut claimed = vec![0_u64; (self.width * self.height).div_ceil(64)];
        for (_, i) in labels.into_iter().rev() {
            results[i] = self.contrast(&nodes[i], &mut claimed);
        }
        results
    }

    fn contrast(&mut self, node: &ElementInfo, claimed: &mut [u64]) -> Option<Contrast> {
        let probe = node.inspected_ink?;
        let [x, y, x1, y1] = probe.bounds;
        // A fractional boundary pixel can include the next row's background or ink.
        let (left, right) = (x.ceil() as usize, (x1.floor() as usize).min(self.width));
        let (top, bottom) = (y.ceil() as usize, (y1.floor() as usize).min(self.height));
        if left >= right || top >= bottom {
            return None;
        }
        let exempt = node.disabled
            || node.blur > 0.
            || probe.blurred
            || node.text.as_deref().is_none_or(|s| s.trim().is_empty());
        let mut unresolved = None;
        self.ranks.clear();
        // Retain only the lowest 2% of the rectangle, even for a full-screen label.
        let limit = (right - left) * (bottom - top) / 50 + 1;
        let mut count = 0;
        for row in top..bottom {
            for col in left..right {
                let pixel = row * self.width + col;
                let word = &mut claimed[pixel / 64];
                let mask = 1_u64 << (pixel % 64);
                if *word & mask != 0 {
                    continue;
                }
                let offset = pixel * 4;
                if self.ink[offset..offset + 4] == self.marker[offset..offset + 4] {
                    continue;
                }
                *word |= mask;
                if exempt || unresolved.is_some() {
                    continue;
                }
                if node.complex_ink {
                    unresolved = Some(Contrast::new(None, None));
                    continue;
                }
                let pair = self.pair(offset);
                let Some(ratio) = pair.ratio else {
                    unresolved = Some(pair);
                    continue;
                };
                count += 1;
                // Positive finite ratios have the same bit order as their numeric order.
                let item = (ratio.to_bits(), offset);
                if self.ranks.len() < limit {
                    self.ranks.push(item);
                } else if let Some(mut largest) = self.ranks.peek_mut()
                    && item < *largest
                {
                    *largest = item;
                }
            }
        }
        if unresolved.is_some() {
            return unresolved;
        }
        // Exclude covered pixels from the percentile. If none remain, the label is covered.
        while self.ranks.len() > count / 50 + 1 {
            self.ranks.pop();
        }
        let offset = self.ranks.peek()?.1;
        Some(self.pair(offset))
    }
}

#[cfg(test)]
#[path = "contrast_tests.rs"]
mod tests;
