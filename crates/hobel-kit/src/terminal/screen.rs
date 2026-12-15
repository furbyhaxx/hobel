use std::borrow::Cow;
use std::ops::{BitOr, BitOrAssign, Range};

/// A cell's default, indexed ANSI, or explicit RGB color.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum TerminalColor {
    /// Use the terminal's default foreground or background.
    #[default]
    Default,
    /// An index into the 256-color ANSI palette.
    Indexed(u8),
    /// A truecolor value in sRGB.
    Rgb(u8, u8, u8),
}

/// A bitset of cell attributes.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct CellFlags(u8);

impl CellFlags {
    /// Increased font weight.
    pub const BOLD: Self = Self(1);
    /// Decreased foreground intensity.
    pub const DIM: Self = Self(2);
    /// Italic text.
    pub const ITALIC: Self = Self(4);
    /// A line under the glyph.
    pub const UNDERLINE: Self = Self(8);
    /// Exchange foreground and background.
    pub const INVERSE: Self = Self(16);
    /// A line through the glyph.
    pub const STRIKETHROUGH: Self = Self(32);
    /// Start of a two-column glyph.
    pub const WIDE: Self = Self(64);
    /// Second column of a two-column glyph; has no glyph of its own.
    pub const WIDE_CONTINUATION: Self = Self(128);

    /// Whether all `other` attributes are set.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Clear the given attributes.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

impl BitOr for CellFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for CellFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// One display cell. `grapheme`, when present, replaces `ch` without copying text out of the screen.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TerminalCell<'a> {
    /// The cell's scalar or the first scalar of `grapheme`.
    pub ch: char,
    /// A composed glyph, such as a scalar with combining marks.
    pub grapheme: Option<&'a str>,
    /// Glyph color.
    pub fg: TerminalColor,
    /// Background color.
    pub bg: TerminalColor,
    /// Glyph and width attributes.
    pub flags: CellFlags,
}

impl Default for TerminalCell<'_> {
    fn default() -> Self {
        Self { ch: ' ', grapheme: None, fg: TerminalColor::Default, bg: TerminalColor::Default, flags: CellFlags::default() }
    }
}

impl<'a> TerminalCell<'a> {
    pub(super) fn text(self, scratch: &'a mut [u8; 4]) -> &'a str {
        self.grapheme.unwrap_or_else(|| self.ch.encode_utf8(scratch))
    }
}

/// Cursor appearance requested by the screen.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum CursorShape {
    /// A filled cell.
    #[default]
    Block,
    /// A vertical line at the left edge of the cell.
    Beam,
    /// A horizontal line at the bottom of the cell.
    Underline,
}

/// A cursor in viewport coordinates.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TerminalCursor {
    /// Zero-based viewport row.
    pub row: u16,
    /// Zero-based column.
    pub col: u16,
    /// Cursor appearance.
    pub shape: CursorShape,
    /// Whether the program displays the cursor.
    pub visible: bool,
}

/// Mouse events a terminal program requested.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum MouseReportingMode {
    /// The program does not request mouse events.
    #[default]
    Off,
    /// Report button events.
    Button,
    /// Report button events and drag motion.
    Drag,
    /// Report button events and all pointer motion.
    Motion,
}

/// Terminal protocol switches advertised by a screen.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct TerminalModes {
    /// Wrap pasted text in bracketed-paste markers.
    pub bracketed_paste: bool,
    /// Notify the program about focus changes.
    pub focus_events: bool,
    /// Send application-mode arrow and Home/End sequences.
    pub app_cursor_keys: bool,
    /// Mouse events requested by the program; the view handles local selection and scrolling.
    pub mouse_reporting: MouseReportingMode,
}

/// A borrowed terminal snapshot. Coordinates are zero-based; reads must agree throughout a view build.
/// Implementations can return borrowed text from their existing parser without copying the grid.
pub trait TerminalScreen {
    /// Number of columns in a row.
    fn cols(&self) -> u16;
    /// Number of rows in the viewport.
    fn rows(&self) -> u16;
    /// Number of retained rows before the live screen.
    fn scrollback_len(&self) -> usize;
    /// Number of rows above the live viewport (`0` follows new output).
    fn viewport_offset(&self) -> usize;
    /// Changes when viewport contents change. A row change must also change its row digest.
    fn generation(&self) -> u64;
    /// Changes when this row's cells, text or soft-wrap state change, including after scrolling.
    fn row_digest(&self, viewport_row: u16) -> u64;
    /// A cell in the viewport, borrowing any composed glyph from the screen.
    fn cell(&self, viewport_row: u16, col: u16) -> TerminalCell<'_>;
    /// The cursor when it is in the viewport.
    fn cursor(&self) -> Option<TerminalCursor>;
    /// Input protocol modes requested by the program.
    fn modes(&self) -> TerminalModes;
    /// Plain row text represented by the cells, without a line break or trailing padding.
    fn line_text(&self, viewport_row: u16) -> Cow<'_, str>;

    /// Absolute index of the oldest retained row. Backends can advance it when dropping history.
    fn first_row(&self) -> usize {
        0
    }

    /// Absolute index of the viewport's first row.
    fn viewport_start(&self) -> usize {
        self.first_row().saturating_add(self.scrollback_len().saturating_sub(self.viewport_offset()))
    }

    /// Revision of the absolute row coordinate space; change it after reindexing or replacing rows.
    fn reflow_epoch(&self) -> u64 {
        0
    }

    /// Whether a viewport row wraps directly into its successor without a newline.
    fn row_wraps(&self, _viewport_row: u16) -> bool {
        false
    }

    /// Cell lookup by absolute row. Override to support selections outside the viewport.
    fn cell_at(&self, row: usize, col: u16) -> Option<TerminalCell<'_>> {
        viewport_row(self, row).map(|y| self.cell(y, col))
    }

    /// Plain text by absolute row. Override alongside [`Self::cell_at`] for off-screen copying.
    fn line_text_at(&self, row: usize) -> Option<Cow<'_, str>> {
        viewport_row(self, row).map(|y| self.line_text(y))
    }

    /// Whether an absolute row wraps into the next; override if rows outside the viewport wrap.
    fn row_wraps_at(&self, row: usize) -> bool {
        viewport_row(self, row).is_some_and(|y| self.row_wraps(y))
    }
}

fn viewport_row(screen: &(impl TerminalScreen + ?Sized), row: usize) -> Option<u16> {
    let y = u16::try_from(row.checked_sub(screen.viewport_start())?).ok()?;
    (y < screen.rows()).then_some(y)
}

/// A selection with inclusive endpoints `(absolute_row, column)`, in either direction.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TerminalSelection {
    /// The cell where the gesture began.
    pub anchor: (usize, u16),
    /// The cell at the moving end of the gesture.
    pub head: (usize, u16),
}

impl TerminalSelection {
    /// Copy selected cells as text, preserving hard newlines but joining soft wraps. Backends
    /// that provide only viewport reads return the visible portion of an off-screen selection.
    pub fn extract_selected_text(&self, screen: &dyn TerminalScreen) -> String {
        let (start, end) = self.ordered();
        let first = start.0.max(screen.first_row());
        let retained = screen.scrollback_len().saturating_add(usize::from(screen.rows()));
        let last = end.0.min(screen.first_row().saturating_add(retained.saturating_sub(1)));
        let mut text = String::new();
        let mut previous = None;
        let cols = screen.cols();
        if cols == 0 || retained == 0 {
            return text;
        }
        for row in first..=last {
            let Some(range) = self.columns(row, cols) else { continue };
            let Some(line) = screen.line_text_at(row) else { continue };
            if previous.is_some_and(|prev| !screen.row_wraps_at(prev)) {
                text.push('\n');
            }
            previous = Some(row);
            if range == (0..cols) {
                text.push_str(&line);
                continue;
            }
            let start = start_of_glyph(screen, row, range.start);
            let mut at = 0;
            let mut begin = 0;
            for col in 0..range.end {
                if col == start {
                    begin = at;
                }
                let Some(cell) = screen.cell_at(row, col) else { break };
                if !cell.flags.contains(CellFlags::WIDE_CONTINUATION) {
                    at += cell.grapheme.map_or_else(|| cell.ch.len_utf8(), str::len);
                }
            }
            if let Some(part) = line.get(begin..at.min(line.len())) {
                text.push_str(part);
            }
        }
        text
    }

    pub(super) fn ordered(self) -> ((usize, u16), (usize, u16)) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    pub(super) fn columns(self, row: usize, cols: u16) -> Option<Range<u16>> {
        let (start, end) = self.ordered();
        if cols == 0 || !(start.0..=end.0).contains(&row) {
            return None;
        }
        let first = if row == start.0 { start.1.min(cols - 1) } else { 0 };
        let last = if row == end.0 { end.1.saturating_add(1).min(cols) } else { cols };
        Some(first..last)
    }
}

fn start_of_glyph(screen: &dyn TerminalScreen, row: usize, col: u16) -> u16 {
    if screen.cell_at(row, col).is_some_and(|cell| cell.flags.contains(CellFlags::WIDE_CONTINUATION)) {
        col.saturating_sub(1)
    } else {
        col
    }
}
