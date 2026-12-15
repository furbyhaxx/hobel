use std::borrow::Cow;
use std::collections::VecDeque;
use std::mem::size_of;

use super::{CellFlags, CursorShape, MouseReportingMode, TerminalCell, TerminalColor, TerminalCursor, TerminalModes, TerminalScreen};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Style {
    fg: TerminalColor,
    bg: TerminalColor,
    flags: CellFlags,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Cell {
    ch: char,
    style: Style,
}

impl Default for Cell {
    fn default() -> Self {
        Self { ch: ' ', style: Style::default() }
    }
}

#[derive(Default)]
struct Row {
    cells: Vec<Cell>,
    clusters: Vec<(u16, String)>,
    wrap_at: Option<u16>,
    digest: u64,
}

impl Row {
    fn bytes(&self) -> usize {
        size_of::<Self>() + self.cells.capacity() * size_of::<Cell>()
            + self.clusters.capacity() * size_of::<(u16, String)>()
            + self.clusters.iter().map(|(_, s)| s.capacity()).sum::<usize>()
    }

    fn cell(&self, col: u16) -> TerminalCell<'_> {
        let Cell { ch, style } = self.cells.get(usize::from(col)).copied().unwrap_or_default();
        let grapheme = self.clusters.binary_search_by_key(&col, |&(x, _)| x).ok().map(|i| self.clusters[i].1.as_str());
        TerminalCell { ch, grapheme, fg: style.fg, bg: style.bg, flags: style.flags }
    }

    fn text(&self) -> Cow<'_, str> {
        let end = self.wrap_at.map_or_else(|| {
            let last_cell = self.cells.iter().rposition(|c| c.ch != ' ').map_or(0, |i| i + 1);
            let last_cluster = self.clusters.last().map_or(0, |&(x, _)| usize::from(x) + 1);
            last_cell.max(last_cluster)
        }, usize::from);
        if end == 0 {
            return Cow::Borrowed("");
        }
        let mut text = String::with_capacity(end);
        for col in 0..end as u16 {
            let cell = self.cell(col);
            if !cell.flags.contains(CellFlags::WIDE_CONTINUATION) {
                text.push_str(cell.text(&mut [0; 4]));
            }
        }
        Cow::Owned(text)
    }

    fn write(&mut self, col: u16, width: u16, mut cell: Cell, cluster: Option<String>) {
        let start = usize::from(col);
        let end = start + usize::from(width);
        self.erase(start, end, Style::default());
        if self.cells.len() < end {
            self.cells.resize(end, Cell::default());
        }
        cell.style.flags.remove(CellFlags::WIDE | CellFlags::WIDE_CONTINUATION);
        if width == 2 {
            cell.style.flags |= CellFlags::WIDE;
            let mut tail = cell.style;
            tail.flags.remove(CellFlags::WIDE);
            tail.flags |= CellFlags::WIDE_CONTINUATION;
            self.cells[start + 1] = Cell { ch: ' ', style: tail };
        }
        self.cells[start] = cell;
        if let Some(cluster) = cluster {
            let at = self.clusters.partition_point(|&(x, _)| x < col);
            self.clusters.insert(at, (col, cluster));
        }
    }

    fn erase(&mut self, start: usize, end: usize, style: Style) {
        let flag_at = |i: usize, flag| self.cells.get(i).is_some_and(|c| c.style.flags.contains(flag));
        let a = if flag_at(start, CellFlags::WIDE_CONTINUATION) { start.saturating_sub(1) } else { start };
        let b = if flag_at(end, CellFlags::WIDE_CONTINUATION) { end + 1 } else { end };
        if self.cells.len() < b && style != Style::default() {
            self.cells.resize(b, Cell::default());
        }
        let len = self.cells.len();
        self.cells[a.min(len)..b.min(len)].fill(Cell { ch: ' ', style });
        if !self.clusters.is_empty() {
            let from = self.clusters.partition_point(|&(x, _)| usize::from(x) < a);
            let to = self.clusters.partition_point(|&(x, _)| usize::from(x) < b);
            self.clusters.drain(from..to);
        }
    }

    fn combine(&mut self, mut col: u16, mark: char) {
        if self.cell(col).flags.contains(CellFlags::WIDE_CONTINUATION) {
            col = col.saturating_sub(1);
        }
        let Some(cell) = self.cells.get(usize::from(col)) else { return };
        match self.clusters.binary_search_by_key(&col, |&(x, _)| x) {
            Ok(at) if self.clusters[at].1.len() < 64 => self.clusters[at].1.push(mark),
            Ok(_) => (),
            Err(at) => {
                let mut text = String::from(cell.ch);
                text.push(mark);
                self.clusters.insert(at, (col, text));
            }
        }
    }
}

#[derive(Default)]
enum Parse {
    #[default]
    Ground,
    Escape,
    EscapeIntermediate,
    ControlString { escape: bool },
    Csi(Csi),
    Utf8 { buf: [u8; 4], len: usize, width: usize },
}

#[derive(Default)]
struct Csi {
    params: [u16; 16],
    pos: usize,
    private: bool,
    space: bool,
    invalid: bool,
}

/// An in-memory terminal for ANSI streams. It has no PTY or platform I/O.
/// It supports basic cursor addressing, clear operations, ANSI colors and attributes, and reflow.
/// History is limited by both row count and the allocated contents of retained rows.
/// For a full VT implementation, supply its screen directly through [`TerminalScreen`].
pub struct TerminalGridBuffer {
    cols: u16,
    rows: u16,
    grid: VecDeque<Row>,
    first: usize,
    offset: usize,
    max_scrollback_rows: usize,
    max_scrollback_bytes: usize,
    history_bytes: usize,
    generation: u64,
    damage_serial: u64,
    reflow_epoch: u64,
    x: u16,
    y: u16,
    style: Style,
    cursor_shape: CursorShape,
    cursor_visible: bool,
    modes: TerminalModes,
    parse: Parse,
}

impl TerminalGridBuffer {
    /// Create a screen, clamping each dimension to one cell minimum. Either history limit can
    /// be zero to disable scrollback. Limits exclude the live screen and queue allocator slack.
    pub fn new(cols: u16, rows: u16, max_scrollback_rows: usize, max_scrollback_bytes: usize) -> Self {
        let rows = rows.max(1);
        Self {
            cols: cols.max(1), rows, grid: (0..rows).map(|_| Row::default()).collect(),
            first: 0, offset: 0, max_scrollback_rows, max_scrollback_bytes, history_bytes: 0,
            generation: 0, damage_serial: 0, reflow_epoch: 0, x: 0, y: 0, style: Style::default(),
            cursor_shape: CursorShape::Block, cursor_visible: true, modes: TerminalModes::default(),
            parse: Parse::default(),
        }
    }

    /// Interpret a stream chunk. UTF-8 scalars and escape sequences may span writes.
    pub fn write(&mut self, bytes: &[u8]) {
        if !bytes.is_empty() {
            self.generation = self.generation.wrapping_add(1);
            for &byte in bytes {
                self.byte(byte);
            }
        }
    }

    /// Scroll to `rows` before the live viewport, clamped to retained history.
    pub fn set_viewport_offset(&mut self, rows: usize) {
        let offset = rows.min(self.scrollback_len());
        if self.offset != offset {
            self.offset = offset;
            self.generation = self.generation.wrapping_add(1);
        }
    }

    /// Change screen dimensions, rejoining soft-wrapped lines before partitioning them at the
    /// new width. Keeps the cursor visible and discards absolute row selections on width changes.
    pub fn resize(&mut self, cols: u16, rows: u16) {
        let (cols, rows) = (cols.max(1), rows.max(1));
        if (cols, rows) == (self.cols, self.rows) {
            return;
        }
        self.generation = self.generation.wrapping_add(1);
        let old_cols = self.cols;
        let old_cursor = self.scrollback_len() + usize::from(self.y);
        let old_view = self.scrollback_len() - self.offset;
        let pinned = self.offset != 0;
        self.cols = cols;
        self.rows = rows;

        let (cursor, x, view) = if cols == old_cols {
            let cursor = self.first + old_cursor;
            self.grid.truncate((old_cursor + usize::from(rows)).max(usize::from(rows)));
            self.history_bytes = self.grid.iter().take(self.scrollback_len()).map(Row::bytes).sum();
            (cursor, self.x, self.first + old_view)
        } else {
            self.reflow_epoch = self.reflow_epoch.wrapping_add(1);
            self.reflow(old_cols, old_cursor, old_view)
        };
        self.grid.resize_with(self.grid.len().max(usize::from(rows)), Row::default);
        self.trim_history();
        let live = self.first + self.scrollback_len();
        self.y = cursor.saturating_sub(live).min(usize::from(rows - 1)) as u16;
        self.x = x;
        self.offset = if pinned { live.saturating_sub(view.max(self.first)) } else { 0 };
    }

    fn reflow(&mut self, old_cols: u16, old_cursor: usize, old_view: usize) -> (usize, u16, usize) {
        let mut old = std::mem::take(&mut self.grid);
        self.history_bytes = 0;
        let used = old.iter().rposition(|row| !row.cells.is_empty() || row.wrap_at.is_some());
        old.truncate(used.map_or(old_cursor, |used| used.max(old_cursor)) + 1);

        let mut out = Row::default();
        let mut x = 0u16;
        let mut cursor = None;
        let mut view = self.first;
        for (i, mut row) in old.into_iter().enumerate() {
            let limit = row.wrap_at.map_or(row.cells.len(), usize::from);
            let end = if i == old_cursor { limit.max(usize::from(self.x)) } else { limit };
            let mut clusters = row.clusters.into_iter().peekable();
            row.cells.resize(end, Cell::default());
            for (source_x, cell) in row.cells.into_iter().enumerate() {
                if cell.style.flags.contains(CellFlags::WIDE_CONTINUATION) {
                    if i == old_cursor && source_x == usize::from(self.x) {
                        cursor = Some((self.first + self.grid.len(), x.saturating_sub(1)));
                    }
                    continue;
                }
                let width = cell_width(cell.ch).clamp(1, self.cols);
                if x > self.cols - width {
                    out.wrap_at = Some(x);
                    self.append_reflow_row(std::mem::take(&mut out));
                    x = 0;
                }
                if i == old_view && source_x == 0 {
                    view = self.first + self.grid.len();
                }
                if i == old_cursor && source_x == usize::from(self.x) {
                    cursor = Some((self.first + self.grid.len(), x));
                }
                if self.past_cursor(cursor) {
                    return finish_reflow(cursor, view);
                }
                let cluster = clusters.next_if(|&(col, _)| usize::from(col) == source_x).map(|(_, text)| text);
                out.write(x, width, cell, cluster);
                x += width;
            }
            if i == old_view && end == 0 {
                view = self.first + self.grid.len();
            }
            if i == old_cursor && cursor.is_none() {
                let pending = self.x == old_cols;
                let at_edge = x == self.cols;
                if at_edge && !pending {
                    out.wrap_at = Some(x);
                    self.append_reflow_row(std::mem::take(&mut out));
                    x = 0;
                }
                cursor = Some((self.first + self.grid.len(), x));
            }
            if self.past_cursor(cursor) {
                return finish_reflow(cursor, view);
            }
            if row.wrap_at.is_none() {
                self.append_reflow_row(std::mem::take(&mut out));
                x = 0;
            }
        }
        if x != 0 {
            self.append_reflow_row(out);
        }
        finish_reflow(cursor, view)
    }

    fn past_cursor(&self, cursor: Option<(usize, u16)>) -> bool {
        cursor.is_some_and(|(row, _)| self.first + self.grid.len() - row >= usize::from(self.rows))
    }

    fn append_reflow_row(&mut self, mut row: Row) {
        self.damage_serial = self.damage_serial.wrapping_add(1);
        row.digest = self.damage_serial;
        self.append(row);
    }

    fn live_row(&mut self, y: u16) -> &mut Row {
        self.damage_serial = self.damage_serial.wrapping_add(1);
        let i = self.scrollback_len() + usize::from(y);
        let row = &mut self.grid[i];
        row.digest = self.damage_serial;
        row
    }

    fn append(&mut self, row: Row) {
        self.grid.push_back(row);
        let len = self.scrollback_len();
        if len > 0 {
            self.history_bytes += self.grid[len - 1].bytes();
            self.trim_history();
        }
    }

    fn trim_history(&mut self) {
        while (self.scrollback_len() > self.max_scrollback_rows || self.history_bytes > self.max_scrollback_bytes)
            && let Some(row) = self.grid.pop_front()
        {
            self.history_bytes -= row.bytes();
            self.first += 1;
        }
        self.offset = self.offset.min(self.scrollback_len());
    }

    fn line_feed(&mut self) {
        if self.y == self.rows - 1 {
            if self.offset != 0 {
                self.offset += 1;
            }
            self.append(Row::default());
        } else {
            self.y += 1;
        }
    }

    fn put(&mut self, ch: char) {
        let width = cell_width(ch).min(self.cols);
        if width == 0 {
            if let Some(prev) = self.x.checked_sub(1) {
                self.live_row(self.y).combine(prev, ch);
            }
            return;
        }
        if self.x > self.cols - width {
            let x = self.x;
            self.live_row(self.y).wrap_at = Some(x);
            self.x = 0;
            self.line_feed();
        }
        let (x, y, style) = (self.x, self.y, self.style);
        self.live_row(y).write(x, width, Cell { ch, style }, None);
        self.x += width;
    }

    fn display_x(&self) -> u16 {
        self.x.min(self.cols - 1)
    }

    fn byte(&mut self, byte: u8) {
        let mut state = std::mem::take(&mut self.parse);
        if let Parse::Utf8 { buf, len, width } = &mut state {
            if (0x80..=0xbf).contains(&byte) {
                buf[*len] = byte;
                *len += 1;
                if len == width {
                    let ch = std::str::from_utf8(&buf[..*len]).ok().and_then(|s| s.chars().next());
                    self.put(ch.unwrap_or(char::REPLACEMENT_CHARACTER));
                } else {
                    self.parse = state;
                }
                return;
            }
            self.put(char::REPLACEMENT_CHARACTER);
            state = Parse::Ground;
        }
        self.parse = match state {
            Parse::ControlString { .. } if matches!(byte, 0x07 | 0x18 | 0x1a) => Parse::Ground,
            Parse::ControlString { escape: true } if byte == b'\\' => Parse::Ground,
            Parse::ControlString { .. } => Parse::ControlString { escape: byte == 0x1b },
            _ if byte == 0x1b => Parse::Escape,
            _ if matches!(byte, 0x18 | 0x1a) => Parse::Ground,
            _ if byte < 0x20 => {
                self.control(byte);
                state
            }
            Parse::Escape => match byte {
                b'[' => Parse::Csi(Csi::default()),
                b']' | b'P' | b'X' | b'^' | b'_' => Parse::ControlString { escape: false },
                b' '..=b'/' => Parse::EscapeIntermediate,
                b'D' | b'E' => {
                    self.x = if byte == b'E' { 0 } else { self.display_x() };
                    self.line_feed();
                    Parse::Ground
                }
                _ => Parse::Ground,
            },
            Parse::EscapeIntermediate => if (b' '..=b'/').contains(&byte) { state } else { Parse::Ground },
            Parse::Csi(mut csi) => match byte {
                b'0'..=b'9' => {
                    let p = &mut csi.params[csi.pos];
                    *p = p.saturating_mul(10).saturating_add(u16::from(byte - b'0'));
                    Parse::Csi(csi)
                }
                b';' if csi.pos + 1 < csi.params.len() => {
                    csi.pos += 1;
                    Parse::Csi(csi)
                }
                b'?' if csi.pos == 0 && csi.params[0] == 0 => {
                    csi.private = true;
                    Parse::Csi(csi)
                }
                b' ' => { csi.space = true; Parse::Csi(csi) }
                b'@'..=b'~' => {
                    if !csi.invalid { self.csi(&csi, byte); }
                    Parse::Ground
                }
                0x7f => Parse::Csi(csi),
                _ => { csi.invalid = true; Parse::Csi(csi) }
            },
            _ => match byte {
                b' '..=b'~' => { self.put(char::from(byte)); Parse::Ground }
                0x7f => Parse::Ground,
                0xc2..=0xf4 => Parse::Utf8 {
                    buf: [byte, 0, 0, 0], len: 1,
                    width: if byte < 0xe0 { 2 } else if byte < 0xf0 { 3 } else { 4 },
                },
                _ => { self.put(char::REPLACEMENT_CHARACTER); Parse::Ground }
            },
        };
    }

    fn control(&mut self, byte: u8) {
        match byte {
            b'\r' => self.x = 0,
            b'\n' | 0x0b | 0x0c => { self.x = self.display_x(); self.line_feed(); }
            b'\t' => self.x = (self.display_x() / 8).saturating_add(1).saturating_mul(8).min(self.cols - 1),
            0x08 => self.x = self.display_x().saturating_sub(1),
            _ => (),
        }
    }

    fn csi(&mut self, csi: &Csi, final_byte: u8) {
        let p = &csi.params[..=csi.pos];
        if csi.private {
            if matches!(final_byte, b'h' | b'l') && !csi.space {
                for &mode in p {
                    self.private_mode(mode, final_byte == b'h');
                }
            }
            return;
        }
        let n = p[0].max(1);
        if csi.space {
            if final_byte == b'q' {
                self.cursor_shape = match p[0] {
                    3 | 4 => CursorShape::Underline,
                    5 | 6 => CursorShape::Beam,
                    _ => CursorShape::Block,
                };
            }
            return;
        }
        match final_byte {
            b'H' | b'f' => {
                self.y = n.min(self.rows) - 1;
                self.x = p.get(1).copied().unwrap_or(0).clamp(1, self.cols) - 1;
            }
            b'A' => { self.y = self.y.saturating_sub(n); self.x = self.display_x(); }
            b'B' => { self.y = self.y.saturating_add(n).min(self.rows - 1); self.x = self.display_x(); }
            b'C' => self.x = self.display_x().saturating_add(n).min(self.cols - 1),
            b'D' => self.x = self.display_x().saturating_sub(n),
            b'G' => self.x = n.min(self.cols) - 1,
            b'd' => { self.y = n.min(self.rows) - 1; self.x = self.display_x(); }
            b'J' => self.erase_display(p[0]),
            b'K' => self.erase_line(p[0]),
            b'm' => self.sgr(p),
            _ => (),
        }
    }

    fn private_mode(&mut self, mode: u16, enabled: bool) {
        match mode {
            1 => self.modes.app_cursor_keys = enabled,
            25 => self.cursor_visible = enabled,
            1000 | 1002 | 1003 => {
                self.modes.mouse_reporting = if enabled {
                    match mode {
                        1000 => MouseReportingMode::Button,
                        1002 => MouseReportingMode::Drag,
                        _ => MouseReportingMode::Motion,
                    }
                } else {
                    MouseReportingMode::Off
                };
            }
            1004 => self.modes.focus_events = enabled,
            2004 => self.modes.bracketed_paste = enabled,
            _ => (),
        }
    }

    fn erase_line(&mut self, mode: u16) {
        let (x, end) = (usize::from(self.display_x()), usize::from(self.cols));
        let range = match mode {
            0 => x..end,
            1 => 0..x + 1,
            2 => 0..end,
            _ => return,
        };
        let style = self.erase_style();
        let row = self.live_row(self.y);
        row.erase(range.start, range.end, style);
        if range.end == end { row.wrap_at = None; }
    }

    fn erase_display(&mut self, mode: u16) {
        let end = usize::from(self.cols);
        let style = self.erase_style();
        let rows = match mode {
            0 => { self.erase_line(0); self.y + 1..self.rows }
            1 => { self.erase_line(1); 0..self.y }
            2 => 0..self.rows,
            3 => {
                let len = self.scrollback_len();
                self.grid.drain(..len);
                self.first += len;
                self.offset = 0;
                self.history_bytes = 0;
                return;
            }
            _ => return,
        };
        for y in rows {
            let row = self.live_row(y);
            row.erase(0, end, style);
            row.wrap_at = None;
        }
    }

    fn erase_style(&self) -> Style {
        let bg = if self.style.flags.contains(CellFlags::INVERSE) { self.style.fg } else { self.style.bg };
        Style { bg, ..Style::default() }
    }

    fn sgr(&mut self, mut params: &[u16]) {
        use CellFlags as F;
        use TerminalColor::Indexed;
        while let Some((&n, rest)) = params.split_first() {
            params = rest;
            match n {
                0 => self.style = Style::default(),
                1 => self.style.flags |= F::BOLD,
                2 => self.style.flags |= F::DIM,
                3 => self.style.flags |= F::ITALIC,
                4 => self.style.flags |= F::UNDERLINE,
                7 => self.style.flags |= F::INVERSE,
                9 => self.style.flags |= F::STRIKETHROUGH,
                22 => self.style.flags.remove(F::BOLD | F::DIM),
                23 => self.style.flags.remove(F::ITALIC),
                24 => self.style.flags.remove(F::UNDERLINE),
                27 => self.style.flags.remove(F::INVERSE),
                29 => self.style.flags.remove(F::STRIKETHROUGH),
                30..=37 => self.style.fg = Indexed((n - 30) as u8),
                40..=47 => self.style.bg = Indexed((n - 40) as u8),
                90..=97 => self.style.fg = Indexed((n - 82) as u8),
                100..=107 => self.style.bg = Indexed((n - 92) as u8),
                39 => self.style.fg = TerminalColor::Default,
                49 => self.style.bg = TerminalColor::Default,
                38 | 48 => {
                    let (value, rest) = match params {
                        [5, index, rest @ ..] => (u8::try_from(*index).ok().map(Indexed), rest),
                        [2, r, g, b, rest @ ..] => {
                            let rgb = [r, g, b].map(|&n| u8::try_from(n).ok());
                            let value = match rgb {
                                [Some(r), Some(g), Some(b)] => Some(TerminalColor::Rgb(r, g, b)),
                                _ => None,
                            };
                            (value, rest)
                        }
                        _ => break,
                    };
                    if let Some(value) = value {
                        if n == 38 { self.style.fg = value; } else { self.style.bg = value; }
                    }
                    params = rest;
                }
                _ => (),
            }
        }
    }

    fn row(&self, absolute: usize) -> Option<&Row> {
        self.grid.get(absolute.checked_sub(self.first)?)
    }

    fn visible_row(&self, y: u16) -> Option<&Row> {
        (y < self.rows).then(|| self.viewport_start() + usize::from(y)).and_then(|i| self.row(i))
    }
}

fn finish_reflow(cursor: Option<(usize, u16)>, view: usize) -> (usize, u16, usize) {
    let (row, col) = cursor.unwrap_or((view, 0));
    (row, col, view)
}

fn cell_width(ch: char) -> u16 {
    match ch {
        '\u{0300}'..='\u{036f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}'
        | '\u{20d0}'..='\u{20ff}' | '\u{fe00}'..='\u{fe0f}' | '\u{fe20}'..='\u{fe2f}' => 0,
        '\u{1100}'..='\u{115f}' | '\u{2329}'..='\u{232a}' | '\u{2e80}'..='\u{a4cf}'
        | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{fe10}'..='\u{fe19}'
        | '\u{fe30}'..='\u{fe6f}' | '\u{ff01}'..='\u{ff60}' | '\u{ffe0}'..='\u{ffe6}'
        | '\u{1f300}'..='\u{1faff}' | '\u{20000}'..='\u{3fffd}' => 2,
        _ => 1,
    }
}

impl TerminalScreen for TerminalGridBuffer {
    fn cols(&self) -> u16 { self.cols }
    fn rows(&self) -> u16 { self.rows }
    fn scrollback_len(&self) -> usize { self.grid.len().saturating_sub(usize::from(self.rows)) }
    fn viewport_offset(&self) -> usize { self.offset }
    fn generation(&self) -> u64 { self.generation }
    fn reflow_epoch(&self) -> u64 { self.reflow_epoch }
    fn first_row(&self) -> usize { self.first }

    fn row_digest(&self, y: u16) -> u64 {
        self.visible_row(y).map_or(0, |row| row.digest)
    }

    fn cell(&self, y: u16, col: u16) -> TerminalCell<'_> {
        self.visible_row(y).map_or_else(TerminalCell::default, |row| row.cell(col))
    }

    fn cursor(&self) -> Option<TerminalCursor> {
        let row = usize::from(self.y) + self.offset;
        (row < usize::from(self.rows)).then(|| TerminalCursor { row: row as u16, col: self.display_x(), shape: self.cursor_shape, visible: self.cursor_visible })
    }

    fn modes(&self) -> TerminalModes { self.modes }

    fn line_text(&self, y: u16) -> Cow<'_, str> {
        self.visible_row(y).map_or(Cow::Borrowed(""), Row::text)
    }

    fn row_wraps(&self, y: u16) -> bool {
        self.visible_row(y).is_some_and(|row| row.wrap_at.is_some())
    }

    fn cell_at(&self, y: usize, col: u16) -> Option<TerminalCell<'_>> {
        self.row(y).map(|row| row.cell(col))
    }

    fn line_text_at(&self, y: usize) -> Option<Cow<'_, str>> {
        self.row(y).map(Row::text)
    }

    fn row_wraps_at(&self, y: usize) -> bool {
        self.row(y).is_some_and(|row| row.wrap_at.is_some())
    }
}
