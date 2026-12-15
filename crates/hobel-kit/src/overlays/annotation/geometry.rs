//! Display/source mapping and the geometry shared by rendering and hit anchoring.

use super::MarkTool;
use crate::zoom_pan::ZoomPan;

pub(super) type Point = [f32; 2];
const EPSILON: f32 = 0.0001;
const STROKE_WIDTH: f32 = 0.006;
const PIN_RADIUS: f32 = 0.018;

/// Axis-aligned ink bounds in normalized source coordinates, clipped to the source frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NormalizedBounds {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width from the left edge.
    pub w: f32,
    /// Height from the top edge.
    pub h: f32,
}

/// Mapping between a frozen source frame and its displayed content rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameTransform {
    rect: [f32; 4],
    dpi: f32,
}

impl FrameTransform {
    /// Resolves display geometry in logical points. The letterboxed rectangle `[x, y, w, h]`
    /// is relative to the container; zoom scales it about its center, then pan is applied
    /// in logical points. DPI converts window logical points to window-relative pixels.
    /// Returns `None` for non-finite or non-positive geometry.
    pub fn new(origin: Point, content_rect: [f32; 4], scale: f32, pan: Point, dpi: f32) -> Option<Self> {
        let [x, y, w, h] = content_rect;
        let (width, height) = (w * scale, h * scale);
        let rect =
            [origin[0] + x + (w - width) * 0.5 + pan[0], origin[1] + y + (h - height) * 0.5 + pan[1], width, height];
        (scale > 0.0
            && dpi.is_finite()
            && dpi > 0.0
            && width > 0.0
            && height > 0.0
            && rect.iter().all(|x| x.is_finite())
            && (rect[0] + width).is_finite()
            && (rect[1] + height).is_finite())
        .then_some(Self { rect, dpi })
    }

    /// Uses the current rendered rectangle of a [ZoomPan] canvas, which already includes fit,
    /// zoom, and pan. The container origin is in window logical points.
    pub fn from_zoom_pan(origin: Point, zoom: &ZoomPan, dpi: f32) -> Option<Self> {
        Self::new(origin, zoom.content_rect(), 1.0, [0.0; 2], dpi)
    }

    /// The rendered source rectangle in window logical points.
    pub fn display_rect(self) -> [f32; 4] {
        self.rect
    }

    /// Converts window-relative physical pixels to normalized source coordinates, rejecting
    /// non-finite points and positions outside the displayed source.
    pub fn normalize(self, pixels: Point) -> Option<Point> {
        let point = self.invert(pixels)?;
        inside(point).then_some(point)
    }

    /// Converts a continuing stroke position to the closest point on or inside the source.
    pub fn normalize_clipped(self, pixels: Point) -> Option<Point> {
        self.invert(pixels).map(|p| p.map(|x| x.clamp(0.0, 1.0)))
    }

    pub(super) fn pixels(self, point: Point) -> Point {
        point.map(|a| a * self.dpi)
    }

    fn invert(self, pixels: Point) -> Option<Point> {
        let [x, y, w, h] = self.rect;
        let p = [((pixels[0] / self.dpi) - x) / w, ((pixels[1] / self.dpi) - y) / h];
        p.iter().all(|v| v.is_finite()).then_some(p)
    }

    pub(super) fn ink(self) -> Ink {
        let [_, _, w, h] = self.rect;
        let short = w.min(h);
        Ink([short / w, short / h])
    }
}

fn inside(point: Point) -> bool {
    point.iter().all(|a| (0.0..=1.0).contains(a))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ink(Point);

impl Ink {
    pub(super) fn pin_radius(self) -> Point {
        self.0.map(|ratio| ratio * PIN_RADIUS)
    }

    pub(super) fn stroke_width(self, size: Point) -> f32 {
        self.0[0] * size[0] * STROKE_WIDTH
    }

    fn wings(self, from: Point, tip: Point) -> [Point; 2] {
        let [rx, ry] = self.0;
        let delta = [(tip[0] - from[0]) / rx, (tip[1] - from[1]) / ry];
        let len = delta[0].hypot(delta[1]);
        let [dx, dy] = delta.map(|v| v / len);
        let back = (len * 0.4).min(0.035);
        let side = back * 0.55;
        [-side, side].map(|offset| [tip[0] + (-dx * back - dy * offset) * rx, tip[1] + (-dy * back + dx * offset) * ry])
    }
}

pub(super) enum Geometry<'a> {
    Pin(Point),
    Circle(Point, Point),
    Box(Point, Point),
    Arrow { from: Point, tip: Point, wings: [Point; 2] },
    Freehand(&'a [Point]),
}

impl<'a> Geometry<'a> {
    pub(super) fn new(tool: MarkTool, origin: Point, points: &'a [Point], ink: Ink) -> Option<Self> {
        let end = points.last().copied().unwrap_or(origin);
        let dx = (end[0] - origin[0]).abs();
        let dy = (end[1] - origin[1]).abs();
        let lo = [origin[0].min(end[0]), origin[1].min(end[1])];
        let hi = [origin[0].max(end[0]), origin[1].max(end[1])];
        match tool {
            MarkTool::Pin => Some(Self::Pin(origin)),
            MarkTool::Circle if dx > EPSILON && dy > EPSILON => Some(Self::Circle(lo, hi)),
            MarkTool::Box if dx > EPSILON && dy > EPSILON => Some(Self::Box(lo, hi)),
            MarkTool::Arrow if dx.hypot(dy) > EPSILON => {
                Some(Self::Arrow { from: origin, tip: end, wings: ink.wings(origin, end) })
            }
            MarkTool::Freehand if points.len() > 1 => Some(Self::Freehand(points)),
            _ => None,
        }
    }

    pub(super) fn anchor(&self) -> Point {
        match *self {
            Self::Pin(at) | Self::Arrow { tip: at, .. } => at,
            Self::Circle(a, b) | Self::Box(a, b) => [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5],
            Self::Freehand(points) => points[0],
        }
    }

    pub(super) fn bounds(&self, ink: Ink) -> NormalizedBounds {
        let points: &[_] = match self {
            Self::Pin(at) => std::slice::from_ref(at),
            Self::Circle(a, b) | Self::Box(a, b) => &[*a, *b],
            Self::Arrow { from, tip, wings } => &[*from, *tip, wings[0], wings[1]],
            Self::Freehand(points) => points,
        };
        let pad =
            if matches!(self, Self::Pin(_)) { ink.pin_radius() } else { ink.0.map(|ratio| ratio * STROKE_WIDTH * 0.5) };
        let (lo, hi) = points.iter().fold(([1.0_f32; 2], [0.0_f32; 2]), |(lo, hi), p| {
            ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])])
        });
        let [x, y] = [(lo[0] - pad[0]).clamp(0.0, 1.0), (lo[1] - pad[1]).clamp(0.0, 1.0)];
        let [right, bottom] = [(hi[0] + pad[0]).clamp(0.0, 1.0), (hi[1] + pad[1]).clamp(0.0, 1.0)];
        NormalizedBounds { x, y, w: right - x, h: bottom - y }
    }
}
