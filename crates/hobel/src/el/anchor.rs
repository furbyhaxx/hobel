//! Anchored overlays: `El::anchored`, `El::anchored_fit` and `El::above`. Where they go is
//! worked out in `runtime/anchor.rs`.
use crate::el::{Align, El};

/// Which side of its anchor an [`El::anchored`] overlay sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Anchor {
    pub key: String,
    pub side: Side,
    pub align: Align,
    pub gap: f32,
    /// [`El::anchored_fit`]: at most as long as the room on the side it goes to.
    pub fit: bool,
    /// [`El::anchored_unscaled`]: at window scale, not its anchor's zoom.
    pub unscaled: bool,
    /// [`El::anchored_round`]: at whole points.
    pub round: bool,
}

/// Placement of a follower relative to its target's presented box.
/// The visible window is the default flip and clamp boundary.
#[derive(Clone, Debug, PartialEq)]
pub struct AnchorSpec {
    side: Side,
    align: Align,
    gap: f32,
    fit: bool,
    hide_clipped: bool,
    boundary: Option<String>,
}

impl AnchorSpec {
    /// Place the follower on this side, hiding it when the target leaves its clip.
    pub fn new(side: Side, align: Align, gap: f32) -> Self {
        Self { side, align, gap, fit: false, hide_clipped: true, boundary: None }
    }

    /// Shrink the initial layout to available space, like [`El::anchored_fit`].
    pub fn fit(mut self, fit: bool) -> Self { self.fit = fit; self }

    /// Set the keyed flip and clamp boundary, like [`El::anchored_in`].
    pub fn boundary(mut self, key: impl Into<String>) -> Self {
        self.boundary = Some(key.into());
        self
    }

    /// Keep a clipped target's follower clamped to the edge when false.
    pub fn hide_when_clipped(mut self, hide: bool) -> Self { self.hide_clipped = hide; self }
}

impl El {
    /// Give this target its ordinary element key for [`El::anchor_follower`].
    /// An already keyed element needs no additional registration.
    pub fn anchor_target(self, key: impl Into<String>) -> Self { self.key(key) }

    /// Follow a keyed target during paint, including scrolling and active motion.
    /// Mount outside the target's clipping ancestors. A missing target suppresses the
    /// follower and its descendants until the target returns.
    pub fn anchor_follower(self, target: impl Into<String>, spec: AnchorSpec) -> Self {
        let mut el = if spec.fit {
            self.anchored_fit(target, spec.side, spec.align, spec.gap)
        } else {
            self.anchored(target, spec.side, spec.align, spec.gap)
        };
        el.cold_mut().hide_clipped_anchor = spec.hide_clipped;
        if let Some(key) = spec.boundary { el = el.anchored_in(key); }
        el
    }


    /// Associates this overlay with a keyed control for modal input routing only.
    /// A full-window scrim can share an anchored popup's owner without moving beside it.
    /// An explicit owner takes precedence over the positioning anchor for this purpose.
    pub fn overlay_owner(mut self, key: impl Into<Box<str>>) -> Self {
        self.handlers.overlay_owner = Some(key.into());
        self
    }

    /// Makes the surface itself a pointer target so presses on empty space or padding
    /// cannot reach a scrim beneath it. Does not add a button role, action or Tab stop.
    pub fn press_barrier(mut self) -> Self {
        self.handlers.press_barrier = true;
        self
    }

    /// Limits [`El::on_escape`] to surfaces inside a modal. Use this when the window handles
    /// Escape itself outside modals, but a nested popup must close before the enclosing modal.
    pub fn escape_in_modal_only(mut self, enabled: bool) -> Self {
        self.handlers.escape_in_modal_only = enabled;
        self
    }

    /// Position an out-of-flow overlay above a keyed element, clamped to the visible window.
    /// Attach the overlay at the root to escape the anchor's clipping ancestors.
    pub fn above(self, key: impl Into<String>, gutter: f32) -> Self {
        self.anchored(key, Side::Top, Align::Start, gutter)
    }
    /// Position an out-of-flow overlay on `side` of a keyed element, aligned along that
    /// side, `gap` points away. It flips to the opposite side when it doesn't fit, and stays
    /// 8 points inside the visible window (excluding safe-area insets and the soft keyboard).
    /// Attach it at the root to escape clipping ancestors; an overlay
    /// mounted before its anchor lifts to draw above it.
    ///
    /// It draws at its anchor's zoom: inside a page drawn at [`El::scale`]`(1.6)`, the overlay
    /// and its text draw 1.6 times their size too, growing away from the anchor. Its gap zooms
    /// with it, and flipping, fitting and the 8-point window margin use its drawn size. Its own
    /// [`El::scale`] replaces the inherited zoom; [`El::anchored_unscaled`] keeps it at window
    /// scale.
    pub fn anchored(mut self, key: impl Into<String>, side: Side, align: Align, gap: f32) -> Self {
        self.style.set_position_absolute();
        let cold = self.cold_mut();
        cold.above = Some(Anchor { key: key.into(), side, align, gap, fit: false, unscaled: false, round: false });
        cold.above_boundary = None;
        cold.hide_clipped_anchor = false;
        cold.dropdown_width = false;
        self
    }
    /// [`El::anchored`], sized to the window as Floating UI's `size` middleware sizes a
    /// dropdown: when the overlay fits on neither side, it goes to the side with more room and
    /// is at most that room long (tall beside a Top or Bottom anchor, wide beside Left or
    /// Right), 8 points inside the window. Along the cross axis, an overlay longer than the
    /// window (minus the 8-point margin on both ends) is clamped to that span too, so a tall
    /// submenu beside its trigger or a wide popover below it stays inside the window. Let a
    /// scroll viewport inside it shrink (`.shrink()` and `.min_h(0.0)` on it and on the
    /// columns around it), so a long list scrolls instead of running off the window.
    pub fn anchored_fit(self, key: impl Into<String>, side: Side, align: Align, gap: f32) -> Self {
        let mut e = self.anchored(key, side, align, gap);
        if let Some(a) = e.cold.get_mut_if_some().and_then(|c| c.above.as_mut()) {
            a.fit = true;
        }
        e
    }
    /// Fit a dropdown above or below its anchor and take the anchor's width, within
    /// the visible boundary. Resolves during layout, including the first frame.
    pub fn dropdown(self, key: impl Into<String>, gap: f32) -> Self {
        let mut surface = self.anchored_fit(key, Side::Bottom, Align::Start, gap);
        surface.cold_mut().dropdown_width = true;
        surface
    }

    /// Keep this [`El::anchored`] overlay at window scale instead of its anchor's zoom, for an
    /// overlay that zooms its own content (or must not zoom). Call it after `anchored`.
    pub fn anchored_unscaled(mut self) -> Self {
        if let Some(a) = self.cold.get_mut_if_some().and_then(|c| c.above.as_mut()) {
            a.unscaled = true;
        }
        self
    }
    /// Put this [`El::anchored`] overlay at whole points, rounding where it goes as Kobalte's
    /// popper rounds Floating UI's position (`Math.round` on x and y), so a menu under a trigger
    /// at half a point lands where a web menu does. Call it after `anchored`.
    pub fn anchored_round(mut self) -> Self {
        if let Some(a) = self.cold.get_mut_if_some().and_then(|c| c.above.as_mut()) {
            a.round = true;
        }
        self
    }
    /// Confine this [`El::anchored`] or [`El::anchored_fit`] overlay to flip, align-flip, clamp
    /// and fit inside the element keyed `boundary_key` (intersected with the window) instead of
    /// the full window viewport, following Floating UI's `boundary` option. Falls back to the
    /// window when no element with `boundary_key` is mounted. Call it after `anchored` or
    /// `anchored_fit`.
    ///
    /// ```no_run
    /// use hobel::{Align, Side, col};
    /// let card = col().key("card").w(240.0).h(120.0)
    ///     .anchored("row-1", Side::Right, Align::Start, 6.0)
    ///     .anchored_in("list-pane");
    /// ```
    pub fn anchored_in(mut self, boundary_key: impl Into<String>) -> Self {
        if self.cold.get().is_some_and(|c| c.above.is_some()) {
            self.cold_mut().above_boundary = Some(boundary_key.into());
        }
        self
    }
}

/// Where an overlay of `size` (width, height) goes next to `trigger` (x0, y0, x1, y1) in a
/// `window` of that size, as the rect (x0, y0, x1, y1) [`El::anchored`] would place it at: on
/// `side` of the trigger, aligned along it, `gap` points away, flipped to the opposite side
/// (and alignment) when it doesn't fit, then kept 8 points inside the window.
///
/// ```
/// use hobel::{Align, Side, anchor_rect};
/// // A 100 x 80 menu under a trigger near the bottom of a 400 x 300 window flips above it.
/// let r = anchor_rect([20.0, 250.0, 60.0, 270.0], (100.0, 80.0), Side::Bottom, Align::Start, 4.0, (400.0, 300.0));
/// assert_eq!(r, [20.0, 166.0, 120.0, 246.0]);
/// ```
pub fn anchor_rect(trigger: [f32; 4], size: (f32, f32), side: Side, align: Align, gap: f32, window: (f32, f32)) -> [f32; 4] {
    anchor_rect_in(trigger, size, side, align, gap, [0.0, 0.0, window.0, window.1])
}

/// Like [`anchor_rect`], bounded inside `bounds` (`[x0, y0, x1, y1]`) instead of the full window,
/// matching [`El::anchored_in`].
///
/// ```
/// use hobel::{Align, Side, anchor_rect_in};
/// // A 256 x 80 card beside a trigger near the right edge of a [100, 0, 500, 600] pane
/// // flips to the left side inside the pane instead of spilling into an adjacent drawer.
/// let r = anchor_rect_in([380.0, 100.0, 480.0, 130.0], (256.0, 80.0), Side::Right, Align::Start, 4.0, [100.0, 0.0, 500.0, 600.0]);
/// assert_eq!(r, [120.0, 100.0, 376.0, 180.0]);
/// ```
pub fn anchor_rect_in(trigger: [f32; 4], size: (f32, f32), side: Side, align: Align, gap: f32, bounds: [f32; 4]) -> [f32; 4] {
    let a = Anchor { key: String::new(), side, align, gap, fit: false, unscaled: false, round: false };
    let (x, y, _, _) = crate::runtime::anchor_position(&a, trigger, size, bounds);
    [x, y, x + size.0, y + size.1]
}
