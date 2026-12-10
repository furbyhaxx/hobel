//! Predictive Back gesture state (`BackEdge`, `PredictiveBack`) on `HostState`, `Cx`, and `Runtime`.
//!
//! Android's predictive Back gesture delivers `progress` (`0.0..=1.0`) and the swipe edge
//! (`Left` or `Right`) per drag frame. Storing `progress` and derived presentation channels in
//! `Live` values on `HostState` lets `Navigator` and stacked pages follow the finger at 120 Hz
//! with zero view commits during the drag and spring smoothly back to `0.0` on cancel.

use hobel_core::Live;
use hobel_motion::Spring;

/// Screen edge from which an interactive predictive-Back swipe started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BackEdge {
    /// Swipe from the left edge (Android `BackEvent.EDGE_LEFT = 0`).
    #[default]
    Left,
    /// Swipe from the right edge (Android `BackEvent.EDGE_RIGHT = 1`).
    Right,
}

impl BackEdge {
    /// Maps an Android `BackEvent.swipeEdge` integer (`0` = left, `1` = right; unknown defaults to `Left`).
    #[inline]
    pub const fn from_android(code: i32) -> Self {
        match code {
            1 => Self::Right,
            _ => Self::Left,
        }
    }

    /// Horizontal shift sign: `+1.0` when swiping inward from the left edge, `-1.0` from the right.
    #[inline]
    pub const fn sign(self) -> f32 {
        match self {
            Self::Left => 1.0,
            Self::Right => -1.0,
        }
    }
}

/// Live predictive-Back gesture channels read from [`Cx::predictive_back`](crate::Cx::predictive_back).
///
/// Bind these to an element's `live_scale`, `live_offset`, or `live_opacity` (optionally smoothed
/// via [`Live::smooth`]) so a route or page follows the finger with zero view rebuilds per drag frame.
#[derive(Clone, Debug)]
pub struct PredictiveBack {
    /// Normalized gesture progress in `0.0..=1.0` (`0.0` at rest).
    pub progress: Live<f32>,
    /// Derived scale factor (`1.0 - 0.08 * progress`) matching Android's predictive-back shrink.
    pub scale: Live<f32>,
    /// Derived horizontal offset `[dx, 0.0]` in points along the swipe edge (`±24.0 * progress`).
    pub offset: Live<[f32; 2]>,
    /// Derived scrim opacity (`0.22 * (1.0 - progress)` while active, or `0.0` at rest) for the underlying page.
    pub scrim_opacity: Live<f32>,
    /// Screen edge from which the current or most recent swipe started.
    pub edge: BackEdge,
    /// Whether a predictive-Back swipe gesture is currently active (`true` between
    /// `set_back_gesture` and `end_back_gesture`).
    pub active: bool,
}

/// Default spring used when a predictive-Back gesture is cancelled and springs back to rest.
pub const PREDICTIVE_BACK_CANCEL_SPRING: Spring = Spring::new(0.28, 0.0);

/// Maximum scale reduction at `progress == 1.0` (`1.0 -> 0.92`).
pub const PREDICTIVE_BACK_SCALE_DROP: f32 = 0.08;

/// Maximum horizontal shift in logical points at `progress == 1.0`.
pub const PREDICTIVE_BACK_SHIFT_PT: f32 = 24.0;

/// Owned by [`HostState`](super::window_requests::HostState). Holds the per-window `Live` channels
/// for predictive Back so updates publish lock-free with zero view commits.
pub(crate) struct PredictiveBackState {
    progress: Live<f32>,
    scale: Live<f32>,
    offset: Live<[f32; 2]>,
    scrim_opacity: Live<f32>,
    edge: BackEdge,
    active: bool,
}

impl Default for PredictiveBackState {
    fn default() -> Self {
        Self::new()
    }
}

impl PredictiveBackState {
    pub(crate) fn new() -> Self {
        Self {
            progress: Live::new(0.0),
            scale: Live::new(1.0),
            offset: Live::new([0.0, 0.0]),
            scrim_opacity: Live::new(0.0),
            edge: BackEdge::Left,
            active: false,
        }
    }

    #[inline]
    pub(crate) fn snapshot(&self) -> PredictiveBack {
        PredictiveBack {
            progress: self.progress.clone(),
            scale: self.scale.clone(),
            offset: self.offset.clone(),
            scrim_opacity: self.scrim_opacity.clone(),
            edge: self.edge,
            active: self.active,
        }
    }

    #[inline]
    pub(crate) fn progress(&self) -> Live<f32> {
        self.progress.clone()
    }

    #[inline]
    pub(crate) fn edge(&self) -> BackEdge {
        self.edge
    }

    /// Updates the live predictive-Back progress (`0.0..=1.0`) and swipe edge while dragging.
    /// Uses `Live::snap` so the page tracks the finger 1:1 without spring lag and with zero commits.
    pub(crate) fn set_gesture(&mut self, progress: f32, edge: BackEdge) -> bool {
        let p = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            return false;
        };
        self.edge = edge;
        self.active = true;
        let scale = 1.0 - PREDICTIVE_BACK_SCALE_DROP * p;
        let dx = edge.sign() * PREDICTIVE_BACK_SHIFT_PT * p;
        let scrim = 0.22 * (1.0 - p);
        let mut changed = false;
        changed |= self.progress.snap(p);
        changed |= self.scale.snap(scale);
        changed |= self.offset.snap([dx, 0.0]);
        changed |= self.scrim_opacity.snap(scrim);
        changed
    }

    /// Ends the active predictive-Back gesture.
    ///
    /// - When `committed` is `false` (cancelled), publishes rest values via `Live::set` so smoothed
    ///   bindings spring back cleanly to `0.0` / `1.0` / `[0.0, 0.0]`.
    /// - When `committed` is `true`, snaps immediately back to rest so the popped/next route
    ///   starts cleanly without a residual cancel spring.
    pub(crate) fn end_gesture(&mut self, committed: bool) -> bool {
        if !self.active && self.progress.get() == 0.0 {
            return false;
        }
        self.active = false;
        let mut changed = false;
        if committed {
            changed |= self.progress.snap(0.0);
            changed |= self.scale.snap(1.0);
            changed |= self.offset.snap([0.0, 0.0]);
            changed |= self.scrim_opacity.snap(0.0);
        } else {
            changed |= self.progress.set(0.0);
            changed |= self.scale.set(1.0);
            changed |= self.offset.set([0.0, 0.0]);
            changed |= self.scrim_opacity.set(0.0);
        }
        changed
    }
}
