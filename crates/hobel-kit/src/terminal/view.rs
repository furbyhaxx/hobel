use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use hobel::{Color, Cx, Direction, El, GridRow, Key, KeyEvent, Phase, Shape, Span, Spring, TextStyle, Tx, el, grid, memo};

use super::{CellFlags, CursorShape, TerminalColor, TerminalCursor, TerminalScreen, TerminalSelection, encode_focus, encode_key, encode_paste};
use crate::Kit;

#[derive(Clone, Copy, Default)]
enum SelectionState {
    #[default]
    Empty,
    Selected(TerminalSelection),
    Dragging { current: TerminalSelection, before: Option<TerminalSelection> },
}

#[derive(Default)]
struct Interaction {
    selection: Cell<SelectionState>,
    coordinates: Cell<Option<(u16, u64)>>,
    focused: Cell<bool>,
    window_active: Cell<Option<bool>>,
    wheel: Cell<f32>,
    last_resize: Cell<Option<(u16, u16)>>,
}

impl Interaction {
    fn sync_coordinates(&self, screen: &dyn TerminalScreen) {
        let key = (screen.cols(), screen.reflow_epoch());
        if self.coordinates.replace(Some(key)) != Some(key) {
            self.selection.set(SelectionState::Empty);
        }
    }

    fn selection(&self) -> Option<TerminalSelection> {
        match self.selection.get() {
            SelectionState::Empty => None,
            SelectionState::Selected(selection) => Some(selection),
            SelectionState::Dragging { current, .. } if current.anchor != current.head => Some(current),
            SelectionState::Dragging { .. } => None,
        }
    }

    fn drag(&self, phase: Phase, at: (usize, u16), cancelled: bool) {
        match phase {
            Phase::Down => self.selection.set(SelectionState::Dragging {
                current: TerminalSelection { anchor: at, head: at }, before: self.selection(),
            }),
            Phase::Move | Phase::Up => {
                let SelectionState::Dragging { mut current, before } = self.selection.get() else { return };
                current.head = at;
                let next = if phase == Phase::Move {
                    SelectionState::Dragging { current, before }
                } else if cancelled {
                    before.map_or(SelectionState::Empty, SelectionState::Selected)
                } else if current.anchor != current.head {
                    SelectionState::Selected(current)
                } else {
                    SelectionState::Empty
                };
                self.selection.set(next);
            }
        }
    }

    fn active(&self) -> bool {
        self.focused.get() && self.window_active.get() != Some(false)
    }
}

#[derive(Clone, Eq, PartialEq)]
struct RowKey {
    digest: u64,
    selection: Option<Range<u16>>,
}

#[derive(Default)]
struct RowCache {
    style: Option<PaintKey>,
    cols: u16,
    rows: Vec<(RowKey, Rc<GridRow>)>,
}

/// Per-terminal view state. Store one instance alongside each screen and keep its element key
/// stable. This holds the user's selection and cached paint rows, not the terminal's text history.
#[derive(Default)]
pub struct TerminalViewState {
    interaction: Interaction,
    rows: RefCell<RowCache>,
    metrics: Cell<Option<(TextStyle, u64, [f32; 2])>>,
}

impl TerminalViewState {
    /// The local selection, excluding a click that is not a drag.
    pub fn selection(&self, screen: &dyn TerminalScreen) -> Option<TerminalSelection> {
        self.interaction.sync_coordinates(screen);
        self.interaction.selection()
    }

    /// Replace the current selection, or clear it with `None`.
    pub fn set_selection(&self, screen: &dyn TerminalScreen, selection: Option<TerminalSelection>) {
        self.interaction.sync_coordinates(screen);
        self.interaction.selection.set(selection.map_or(SelectionState::Empty, SelectionState::Selected));
    }

    fn metrics(&self, font: TextStyle, epoch: u64) -> [f32; 2] {
        if let Some((cached_font, cached_epoch, size)) = self.metrics.get()
            && (cached_font, cached_epoch) == (font, epoch)
        {
            return size;
        }
        let width = hobel::text::measure("0000000000000000", &[], font, None).0 / 16.0;
        let size = [width.max(1.0), font.line_px().max(1.0)];
        self.metrics.set(Some((font, epoch, size)));
        size
    }

    fn cached_rows(&self, screen: &dyn TerminalScreen, dims: (u16, u16), paint: &Paint, key: PaintKey, selection: Option<TerminalSelection>) -> Vec<Rc<GridRow>> {
        let (cols, rows) = dims;
        let mut cache = self.rows.borrow_mut();
        if cache.style != Some(key) || cache.cols != cols {
            cache.rows.clear();
            cache.style = Some(key);
            cache.cols = cols;
        }
        cache.rows.truncate(usize::from(rows));
        let first = screen.viewport_start();
        for y in 0..rows {
            let row_key = RowKey { digest: screen.row_digest(y), selection: selection.and_then(|s| s.columns(first + usize::from(y), cols)) };
            let at = usize::from(y);
            if let Some((current, row)) = cache.rows.get_mut(at) {
                if *current != row_key {
                    *row = Rc::new(paint.row(screen, y, cols, row_key.selection.clone()));
                    *current = row_key;
                }
            } else {
                let row = Rc::new(paint.row(screen, y, cols, row_key.selection.clone()));
                cache.rows.push((row_key, row));
            }
        }
        cache.rows.iter().map(|(_, row)| Rc::clone(row)).collect()
    }
}

type ReadScreen<S> = for<'a> fn(&'a S) -> &'a dyn TerminalScreen;
type ViewState<S> = fn(&S) -> &TerminalViewState;
type Input<S> = fn(&mut S, Vec<u8>, &mut Tx);
type Scroll<S> = fn(&mut S, usize, &mut Tx);
type Resize<S> = fn(&mut S, u16, u16, &mut Tx);

/// Terminal widget driven by a borrowed [`TerminalScreen`]. Uses the framework's cached grid
/// painter and its accessible terminal text runs. It does not start a timer or a transport.
///
/// ```
/// use hobel::{Cx, El};
/// use hobel_kit::{Kit, TerminalGridBuffer, TerminalView, TerminalViewState};
///
/// struct Session {
///     screen: TerminalGridBuffer,
///     view: TerminalViewState,
///     outgoing: Vec<Vec<u8>>,
/// }
///
/// fn view(s: &Session, cx: &mut Cx<Session>) -> El {
///     let kit = Kit::for_cx(cx.system_dark(), cx);
///     TerminalView::new("console", |s: &Session| &s.screen, |s| &s.view)
///         .label("Console")
///         .on_input(|s, bytes, _| s.outgoing.push(bytes))
///         .on_scroll(|s, offset, _| s.screen.set_viewport_offset(offset))
///         .on_resize(|s, cols, rows, _| s.screen.resize(cols, rows))
///         .build(s, cx, &kit)
/// }
/// ```
pub struct TerminalView<S> {
    key: String,
    label: Option<String>,
    screen: ReadScreen<S>,
    state: ViewState<S>,
    input: Option<Input<S>>,
    scroll: Option<Scroll<S>>,
    resize: Option<Resize<S>>,
}

impl<S: 'static> TerminalView<S> {
    /// Create a view with a stable, window-unique element key and state readers. A replacement
    /// backend must supply a fresh generation and row digests, as it would after new output.
    pub fn new(key: impl Into<String>, screen: ReadScreen<S>, state: ViewState<S>) -> Self {
        Self { key: key.into(), label: None, screen, state, input: None, scroll: None, resize: None }
    }

    /// Set the terminal's accessible name.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Handle bytes from terminal keyboard, clipboard paste, and focus events.
    pub fn on_input(mut self, f: Input<S>) -> Self {
        self.input = Some(f);
        self
    }

    /// Handle a wheel request. Apply the new offset to the screen and rebuild the view.
    pub fn on_scroll(mut self, f: Scroll<S>) -> Self {
        self.scroll = Some(f);
        self
    }

    /// Handle window-space changes as `(columns, rows)`. Apply them to the screen or its transport.
    pub fn on_resize(mut self, f: Resize<S>) -> Self {
        self.resize = Some(f);
        self
    }

    /// Fills the available space with a clipped grid. For a nested terminal, forward native
    /// window focus and host paste from the owning root via [`Self::window_focus`] and [`Self::paste`].
    pub fn build(self, s: &S, cx: &mut Cx<S>, kit: &Kit) -> El {
        let screen = (self.screen)(s);
        let state = (self.state)(s);
        let selection = state.selection(screen);
        let font = kit.ty.mono.features("'liga' 0, 'calt' 0");
        let font_epoch = hobel::text::font_epoch();
        let metrics = state.metrics(font, font_epoch);
        let available = cx.layout_size(&self.key).map_or((u16::MAX, u16::MAX), |size| dimensions(size, metrics));
        let dims = (screen.cols().min(available.0), screen.rows().min(available.1));
        let cursor = screen.cursor().filter(|c| c.visible && c.row < dims.1 && c.col < dims.0);
        let paint = Paint { font, metrics, fg: kit.c.text_base, bg: kit.c.bg_base, selection: kit.selection(), cursor: kit.c.border_focus };
        let paint_key = paint.key(font_epoch);
        let version = (
            (screen.generation(), screen.viewport_start(), screen.reflow_epoch(), dims, cursor, selection),
            (paint_key, &self.label, state.interaction.active()),
            (self.screen, self.state, self.input, self.scroll),
        );
        let key = self.key.clone();
        let terminal = memo(key, version, || {
            let rows = state.cached_rows(screen, dims, &paint, paint_key, selection);
            let mut e = grid(dims.0, metrics[0], metrics[1], rows)
                .key(&self.key).dir(Direction::Ltr).w_full().h_full().min_w(0.0).min_h(0.0)
                .clip_soft(0.0).fill(paint.bg).focusable(true).focus_ring(1.0, 0.0, paint.cursor)
                .motion(Spring::NONE);
            if let Some(label) = &self.label {
                e = e.label(label);
            }
            if let Some(c) = cursor {
                e = e.grid_caret(c.col, c.row).child(paint.cursor(c, state.interaction.active()));
            }
            self.bind(e, metrics)
        });
        let (screen, state, input) = (self.screen, self.state, self.input);
        let mut root = el().key(format!("terminal-layout/{}", self.key)).w_full().h_full().min_w(0.0).min_h(0.0)
            .child(terminal)
            .on_window_focus(move |s: &mut S, focused, tx| {
                focus_edge(s, tx, screen, state, input, |i| i.window_active.set(Some(focused)));
            });
        if let Some(send) = input {
            root = root.on_paste(move |s: &mut S, text, tx| paste(s, text, tx, screen, state, send));
        }
        if let Some(resize) = self.resize {
            root = root.on_drawn_layout_tx(move |s: &mut S, [_, _, w, h], tx| {
                let target = screen(s);
                let size = dimensions([w, h], metrics);
                let last = state(s).interaction.last_resize.replace(Some(size));
                if Some(size) != last && size != (target.cols(), target.rows()) {
                    resize(s, size.0, size.1, tx);
                } else {
                    tx.live_only();
                }
            });
        }
        root
    }

    /// Forwards a host window activation event from an enclosing root.
    pub fn window_focus(&self, s: &mut S, focused: bool, tx: &mut Tx) {
        focus_edge(s, tx, self.screen, self.state, self.input, |i| i.window_active.set(Some(focused)));
    }

    /// Forwards a host paste from an enclosing root. Only the focused terminal sends bytes.
    pub fn paste(&self, s: &mut S, text: &str, tx: &mut Tx) {
        if let Some(send) = self.input {
            paste(s, text, tx, self.screen, self.state, send);
        } else {
            tx.live_only();
        }
    }

    fn bind(&self, mut e: El, metrics: [f32; 2]) -> El {
        let key = self.key.clone();
        let Self { screen, state, input, scroll, .. } = *self;
        e = e.drag_threshold(0.0).on_drag(move |s: &mut S, drag, tx| {
            let target = screen(s);
            if drag.phase == Phase::Down {
                tx.focus(&key, false);
            }
            if target.cols() == 0 || target.rows() == 0 {
                return;
            }
            let interaction = &state(s).interaction;
            interaction.sync_coordinates(target);
            let row = ((drag.y / metrics[1]).floor() as u16).min(target.rows() - 1);
            let col = ((drag.x / metrics[0]).floor() as u16).min(target.cols() - 1);
            let col = if target.cell(row, col).flags.contains(CellFlags::WIDE_CONTINUATION) { col.saturating_sub(1) } else { col };
            let before = interaction.selection();
            interaction.drag(drag.phase, (target.viewport_start() + usize::from(row), col), drag.cancelled());
            if drag.phase != Phase::Down && before == interaction.selection() {
                tx.live_only();
            }
        });
        e = e.on_key(move |s: &mut S, event, tx| {
            if clipboard_shortcut(event, 'c') {
                if let Some(selection) = state(s).selection(screen(s)) {
                    tx.copy(selection.extract_selected_text(screen(s)));
                }
                tx.live_only();
                return true;
            }
            let Some(send) = input else { return false };
            if clipboard_shortcut(event, 'v') || event.edit_command() == Some('v') && event.key == Key::Insert {
                tx.read_clipboard(move |s: &mut S, data, tx| paste(s, data.text(), tx, screen, state, send));
                tx.live_only();
                return true;
            }
            let bytes = encode_key(event, screen(s).modes());
            if bytes.is_empty() {
                return false;
            }
            send(s, bytes, tx);
            true
        });
        e = e.on_focus_change(move |s: &mut S, focus, tx| {
            focus_edge(s, tx, screen, state, input, |i| i.focused.set(focus));
        });
        if let Some(scroll) = scroll {
            e = e.on_wheel(move |s: &mut S, event, tx| {
                let target = screen(s);
                let old = target.viewport_offset();
                let history = target.scrollback_len();
                let wheel = &state(s).interaction.wheel;
                if !event.dy.is_finite() || event.dy == 0.0 || event.dy > 0.0 && old >= history || event.dy < 0.0 && old == 0 {
                    wheel.set(0.0);
                    return false;
                }
                let distance = if event.precise { wheel.get() + event.dy / metrics[1] } else { event.dy.signum() * (event.dy.abs() / metrics[1]).round().max(1.0) };
                let rows = distance as isize;
                let next = old.saturating_add_signed(rows).min(history);
                wheel.set(if (next == 0 && distance < 0.0) || (next == history && distance > 0.0) { 0.0 } else { distance.fract() });
                if next != old {
                    scroll(s, next, tx);
                } else {
                    tx.live_only();
                }
                true
            });
        }
        e
    }
}

fn clipboard_shortcut(event: &KeyEvent, letter: char) -> bool {
    !event.mods.alt && event.is_command(letter)
        && ((event.mods.ctrl && event.mods.shift && !event.mods.logo) || (event.mods.cmd && !event.mods.ctrl))
}

fn paste<S>(s: &mut S, text: &str, tx: &mut Tx, screen: ReadScreen<S>, state: ViewState<S>, send: Input<S>) {
    if state(s).interaction.active() && !text.is_empty() {
        send(s, encode_paste(text, screen(s).modes()), tx);
    } else {
        tx.live_only();
    }
}

fn focus_edge<S>(s: &mut S, tx: &mut Tx, screen: ReadScreen<S>, state: ViewState<S>, input: Option<Input<S>>, update: impl FnOnce(&Interaction)) {
    let interaction = &state(s).interaction;
    let was = interaction.active();
    update(interaction);
    let active = interaction.active();
    if active != was && let Some(send) = input {
        let bytes = encode_focus(active, screen(s).modes());
        if !bytes.is_empty() {
            send(s, bytes, tx);
        }
    }
}

fn dimensions([w, h]: [f32; 2], [cw, ch]: [f32; 2]) -> (u16, u16) {
    (((w / cw).floor() as u16).max(1), ((h / ch).floor() as u16).max(1))
}

#[derive(Clone, Copy, Debug, Hash, PartialEq)]
struct PaintKey {
    metrics: [u32; 2],
    font_epoch: u64,
    font: TextStyle,
    colors: [[u32; 4]; 4],
}

struct Paint {
    metrics: [f32; 2],
    font: TextStyle,
    fg: Color,
    bg: Color,
    selection: Color,
    cursor: Color,
}

impl Paint {
    fn key(&self, font_epoch: u64) -> PaintKey {
        PaintKey {
            metrics: self.metrics.map(f32::to_bits), font_epoch,
            font: self.font,
            colors: [self.fg, self.bg, self.selection, self.cursor].map(|c| [c.r, c.g, c.b, c.a].map(f32::to_bits)),
        }
    }

    fn row(&self, screen: &dyn TerminalScreen, row: u16, cols: u16, selection: Option<Range<u16>>) -> GridRow {
        let mut line = String::with_capacity(usize::from(cols));
        let mut spans = Vec::new();
        let mut fills = Vec::new();
        let mut pinned = Vec::new();
        let mut shape = Shape::new();
        let mut ink = (0, self.fg, CellFlags::default());
        let mut paper = (0, self.bg);
        let [cw, ch] = self.metrics;
        for col in 0..cols {
            let cell = screen.cell(row, col);
            let (mut fg, mut bg) = (resolve(cell.fg, self.fg), resolve(cell.bg, self.bg));
            if cell.flags.contains(CellFlags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            if cell.flags.contains(CellFlags::DIM) {
                fg = fg.mix(bg, 0.45);
            }
            let continuation = cell.flags.contains(CellFlags::WIDE_CONTINUATION);
            let wide = cell.flags.contains(CellFlags::WIDE) && col + 1 < cols;
            if selection.as_ref().is_some_and(|sel| sel.contains(&col)
                || wide && sel.contains(&(col + 1))
                || continuation && sel.contains(&col.saturating_sub(1)))
            {
                bg = crate::over(self.selection, bg);
            }
            if bg != paper.1 {
                if paper.1 != self.bg { fills.push((paper.0, col, paper.1)); }
                paper = (col, bg);
            }
            let width = if wide { 2 } else { 1 };
            let pinned_cell = !continuation && (wide || cell.grapheme.is_some() || !cell.ch.is_ascii());
            let mut glyph_flags = CellFlags::default();
            for flag in [CellFlags::BOLD, CellFlags::ITALIC] {
                if cell.flags.contains(flag) { glyph_flags |= flag; }
            }
            if (fg, glyph_flags) != (ink.1, ink.2) {
                push_span(&mut spans, ink, line.len());
                ink = (line.len(), fg, glyph_flags);
            }
            if pinned_cell {
                let mut style = self.font;
                if glyph_flags.contains(CellFlags::BOLD) { style.weight = 700.0; }
                if glyph_flags.contains(CellFlags::ITALIC) { style = style.italic(); }
                pinned.push((col, width, cell.text(&mut [0; 4]).to_owned(), style, fg));
            }
            line.push(if continuation || pinned_cell { ' ' } else { cell.ch });
            if !continuation {
                for (flag, height) in [(CellFlags::UNDERLINE, ch - 2.0), (CellFlags::STRIKETHROUGH, ch * 0.52)] {
                    if cell.flags.contains(flag) {
                        shape = shape.rect([f32::from(col) * cw, height.max(0.0), f32::from(width) * cw, 1.0], fg);
                    }
                }
            }
        }
        push_span(&mut spans, ink, line.len());
        if paper.1 != self.bg { fills.push((paper.0, cols, paper.1)); }
        let mut result = GridRow::new(line, spans, self.font).wraps(screen.row_wraps(row)).shape(shape);
        for (start, end, color) in fills { result = result.fill(start, end, color); }
        for (col, width, glyph, style, color) in pinned { result = result.cell(col, width, glyph, style, color); }
        result
    }

    fn cursor(&self, cursor: TerminalCursor, active: bool) -> El {
        let [cw, ch] = self.metrics;
        let (w, h) = match cursor.shape {
            CursorShape::Block => (cw, ch),
            CursorShape::Beam => (cw.min(2.0), ch),
            CursorShape::Underline => (cw, ch.min(2.0)),
        };
        let x = f32::from(cursor.col) * cw;
        let y = f32::from(cursor.row) * ch + ch - h;
        let e = el().key("cursor").a11y_hidden().pin(Some(x), Some(y), None, None).size(w, h).motion(Spring::NONE);
        match (cursor.shape, active) {
            (CursorShape::Block, false) => e.border(1.0, self.cursor),
            (CursorShape::Block, true) => e.fill(self.cursor.alpha(0.45)),
            (_, active) => e.fill(self.cursor.alpha(if active { 1.0 } else { 0.65 })),
        }
    }
}

fn push_span(spans: &mut Vec<Span>, (start, color, flags): (usize, Color, CellFlags), end: usize) {
    if start < end {
        let mut span = Span::new(start, end).color(color);
        if flags.contains(CellFlags::BOLD) { span = span.weight(700.0); }
        if flags.contains(CellFlags::ITALIC) { span = span.italic(); }
        spans.push(span);
    }
}

fn resolve(color: TerminalColor, default: Color) -> Color {
    use TerminalColor::{Default, Indexed, Rgb};
    const ANSI: [[u8; 3]; 16] = [
        [0, 0, 0], [128, 0, 0], [0, 128, 0], [128, 128, 0], [0, 0, 128], [128, 0, 128], [0, 128, 128], [192, 192, 192],
        [128, 128, 128], [255, 0, 0], [0, 255, 0], [255, 255, 0], [0, 0, 255], [255, 0, 255], [0, 255, 255], [255, 255, 255],
    ];
    let chan = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
    let [r, g, b] = match color {
        Default => return default,
        Rgb(r, g, b) => [r, g, b],
        Indexed(n @ 0..=15) => ANSI[usize::from(n)],
        Indexed(n @ 16..=231) => {
            let n = n - 16;
            [chan(n / 36), chan(n / 6 % 6), chan(n % 6)]
        }
        Indexed(n) => [8 + 10 * (n - 232); 3],
    }.map(|c| hobel::color::srgb_decode(f32::from(c) / 255.0));
    Color { r, g, b, a: 1.0 }
}
