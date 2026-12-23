use hobel::{col, row, Cx, El, GridTrack};

/// Width of the sidebar a [`Scaffold`](crate::Scaffold) shows in place of its bottom tabs.
pub const SIDEBAR_WIDTH: f32 = 240.0;
/// Window width in points from which a [`Scaffold`](crate::Scaffold) shows that sidebar.
pub const SIDEBAR_BREAKPOINT: f32 = 720.0;

/// How much room a screen or pane has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WidthClass {
    /// Under 600 pt: phones, and narrow panes and windows.
    Compact,
    /// 600 to 959 pt: tablets, foldables and half-width desktop windows.
    Medium,
    /// 960 pt and up.
    Expanded,
}

/// The room a screen or pane has to lay itself out in, so one view function fits every device.
///
/// Take it from the window with [`Adaptive::of`]; [`ListDetail`](crate::ListDetail) hands each of
/// its panes one with the pane's own width. Decide from it, never from the platform.
///
/// ```
/// use hobel_kit::Adaptive;
/// let phone = Adaptive::for_width(390.0, true);
/// let desktop = Adaptive::for_width(1040.0, false);
/// assert!(phone.is_compact() && phone.columns(160.0) == 2);
/// assert!(!desktop.is_compact() && desktop.columns(220.0) == 4);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adaptive {
    /// Width available to the screen or pane, in points.
    pub width: f32,
    /// Height of the window less the safe areas and the software keyboard, in points. A phone on
    /// its side has about 380, with its keyboard up about 120.
    pub height: f32,
    /// Fingers rather than a mouse drive the window.
    pub touch: bool,
    /// The text size set in the system, 1 by default. Larger text gets fewer columns.
    pub text_scale: f32,
}

impl Adaptive {
    /// The content area of a [`Scaffold`](crate::Scaffold) with navigation filling the window:
    /// the window's width less the side safe areas and, when it shows, the sidebar.
    pub fn of<S>(cx: &Cx<S>) -> Self {
        let full = Self::full(cx);
        let sidebar = if cx.window_size().0 < SIDEBAR_BREAKPOINT { 0.0 } else { SIDEBAR_WIDTH };
        Self { width: full.width - sidebar, ..full }
    }

    /// The whole window less the side safe areas, for screens without navigation.
    pub fn full<S>(cx: &Cx<S>) -> Self {
        let [top, right, bottom, left] = cx.safe_area();
        let (width, height) = cx.window_size();
        Self {
            height: height - top - bottom.max(cx.keyboard_inset()),
            text_scale: cx.system_text_scale().clamp(1.0, 2.0),
            ..Self::for_width(width - left - right, cx.touch_controls())
        }
    }

    /// A pane of a known width in a window tall enough for anything.
    pub const fn for_width(width: f32, touch: bool) -> Self {
        Self { width, height: f32::INFINITY, touch, text_scale: 1.0 }
    }

    /// The width class.
    pub fn class(&self) -> WidthClass {
        match self.width {
            w if w < 600.0 => WidthClass::Compact,
            w if w < 960.0 => WidthClass::Medium,
            _ => WidthClass::Expanded,
        }
    }

    /// Under 600 pt wide: stack things, and show one pane at a time.
    pub fn is_compact(&self) -> bool {
        self.class() == WidthClass::Compact
    }

    /// Side margin between the screen's edge and its content.
    pub fn gutter(&self) -> f32 {
        match self.class() {
            WidthClass::Compact => 16.0,
            WidthClass::Medium => 24.0,
            WidthClass::Expanded => 32.0,
        }
    }

    /// How many columns at least `min_width` wide fit between the gutters, at least one.
    pub fn columns(&self, min_width: f32) -> usize {
        let gap = GRID_GAP;
        let min_width = min_width * self.text_scale;
        let room = self.width.min(super::STANDARD_WIDTH) - 2.0 * self.gutter();
        (((room + gap) / (min_width + gap)).floor() as usize).max(1)
    }

    /// Lays out a handful of [`StatTile`](crate::StatTile)s or other small cards: all in one row
    /// where each gets at least 104 pt, else in even rows of two, or below each other when large
    /// text leaves no room for two.
    pub fn tiles(&self, items: impl IntoIterator<Item = El>) -> El {
        let items: Vec<El> = items.into_iter().collect();
        let fit = self.columns(104.0);
        let columns = if fit >= items.len() { items.len() } else { fit.min(2) };
        rows(columns, items)
    }

    /// Lays `items` out in as many equal columns of at least `min_width` as fit ([`Self::columns`]).
    /// Items in a row share its height. The last row keeps the column width.
    pub fn grid(&self, min_width: f32, items: impl IntoIterator<Item = El>) -> El {
        rows(self.columns(min_width), items)
    }
}

fn rows(columns: usize, items: impl IntoIterator<Item = El>) -> El {
    let columns = columns.max(1);
    let tracks = vec![GridTrack::new(0.0, 1.0); columns];
    let mut items = items.into_iter().peekable();
    let mut grid = col().w_full().gap(GRID_GAP);
    while items.peek().is_some() {
        let cells = items.by_ref().take(columns).map(|e| e.min_w(0.0));
        grid = grid.child(row().w_full().grid_columns(&tracks).gap(GRID_GAP).children(cells));
    }
    grid
}

const GRID_GAP: f32 = 12.0;
