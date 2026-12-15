use std::borrow::Cow;
use std::cell::Cell;

use hobel::accesskit::Role;
use hobel::test::TestApp;
use hobel::{Cx, El, Key, KeyEvent, Mods, WheelEvent};

use super::*;
use crate::Kit;

#[test]
fn ansi_controls_attributes_and_stream_boundaries() {
    let mut screen = TerminalGridBuffer::new(8, 3, 10, 4096);
    screen.write(b"ab\t!\r\nsecd\x08ond\x1b[1;2H\x1b[1;2;3;4;7;9;91;48;2;1;2;3m\xe7");
    screen.write(b"\x95\x8c\x1b[22;23;24;27;29;38;5;201mX\x1b[?1;1004;2004h\x1b[5 q");
    assert_eq!(screen.line_text(0), "a界X   !");
    assert_eq!(screen.line_text(1), "second");
    let wide = screen.cell(0, 1);
    assert_eq!(wide.fg, TerminalColor::Indexed(9));
    assert_eq!(wide.bg, TerminalColor::Rgb(1, 2, 3));
    assert!(wide.flags.contains(CellFlags::BOLD | CellFlags::DIM | CellFlags::ITALIC | CellFlags::UNDERLINE | CellFlags::INVERSE | CellFlags::STRIKETHROUGH | CellFlags::WIDE));
    assert!(screen.cell(0, 2).flags.contains(CellFlags::WIDE_CONTINUATION));
    assert_eq!(screen.cell(0, 3).fg, TerminalColor::Indexed(201));
    assert_eq!(screen.cell(0, 3).flags, CellFlags::default());
    assert_eq!(screen.cursor().unwrap().shape, CursorShape::Beam);
    assert!(screen.modes().app_cursor_keys && screen.modes().focus_events && screen.modes().bracketed_paste);

    let row1 = screen.row_digest(1);
    screen.write(b"\x1b[0m\x1b[2D\x1b[0K");
    assert_eq!(screen.line_text(0), "a", "erasing a wide tail also clears its lead");
    assert_eq!(screen.row_digest(1), row1);
    screen.write(b"\x1b[2B\x1b[2C!\x1b[1A\x1b[1D\x1b[1J");
    assert_eq!(screen.line_text(0), "");
    assert_eq!(screen.line_text(1), "     d");
    assert_eq!(screen.line_text(2), "    !");
    screen.write(b"\x1b]title payload\x1b\\\x1b[2J\x1b[?1;1004;2004l\x1b[?25l");
    assert!((0..screen.rows()).all(|row| screen.line_text(row).is_empty()));
    assert_eq!(screen.modes(), TerminalModes::default());
    assert!(!screen.cursor().unwrap().visible);
}

#[test]
fn rows_from_one_write_have_distinct_damage_when_they_move_into_view() {
    let mut screen = TerminalGridBuffer::new(4, 2, 4, 4096);
    screen.write(b"0000\r\n1111\r\n2222");
    let digest = screen.row_digest(0);
    assert_eq!(screen.line_text(0), "1111");
    screen.set_viewport_offset(1);
    assert_eq!(screen.line_text(0), "0000");
    assert_ne!(screen.row_digest(0), digest);
    assert_eq!(screen.row_digest(1), digest);
}

#[test]
fn scrollback_is_bounded_by_rows_and_bytes_and_keeps_the_read_view_pinned() {
    let mut counted = TerminalGridBuffer::new(160, 2, 2, usize::MAX);
    let mut byte_limited = TerminalGridBuffer::new(160, 2, 99, 512);
    for b in *b"abcde" {
        for screen in [&mut counted, &mut byte_limited] {
            screen.write(&[b; 160]);
            screen.write(b"\r\n");
        }
    }
    assert_eq!(counted.scrollback_len(), 2);
    assert_eq!(byte_limited.scrollback_len(), 0, "the row's allocated cells alone exceed the byte cap");
    counted.set_viewport_offset(1);
    let view = counted.viewport_start();
    assert!(counted.line_text(0).starts_with('d'));
    counted.write(b"f\r\n");
    assert_eq!(counted.viewport_start(), view);
    assert!(counted.line_text(0).starts_with('d'));
    assert!(counted.cursor().is_none());
    counted.write(b"\x1b[3J");
    assert_eq!(counted.scrollback_len(), 0);
    assert_eq!(counted.viewport_offset(), 0);
}

#[test]
fn reflow_rejoins_soft_lines_and_preserves_wide_cells_and_hard_breaks() {
    let mut screen = TerminalGridBuffer::new(4, 4, 8, 4096);
    screen.write("ab界cd\r\ne\u{301}f".as_bytes());
    assert!(screen.row_wraps(0));
    screen.resize(3, 5);
    assert_eq!(screen.line_text(0), "ab");
    assert_eq!(screen.line_text(1), "界c");
    assert_eq!(screen.line_text(2), "d");
    assert_eq!(screen.line_text(3), "e\u{301}f");
    assert_eq!(screen.cursor().map(|c| (c.row, c.col)), Some((3, 2)));
    assert!(screen.row_wraps(0) && screen.row_wraps(1) && !screen.row_wraps(2));
    assert!(screen.cell(1, 1).flags.contains(CellFlags::WIDE_CONTINUATION));
    screen.resize(6, 2);
    assert_eq!(screen.line_text(0), "ab界cd");
    assert_eq!(screen.line_text(1), "e\u{301}f");
    screen.write(b"!");
    assert_eq!(screen.line_text(1), "e\u{301}f!");
}

#[test]
fn selecting_cells_copies_clusters_and_history_without_soft_line_breaks() {
    let mut screen = TerminalGridBuffer::new(4, 2, 10, 4096);
    screen.write("a界bc\r\ne\u{301}f\r\ng".as_bytes());
    let select = TerminalSelection { anchor: (2, 0), head: (0, 2) };
    assert_eq!(select.extract_selected_text(&screen), "界bc\ne\u{301}");
    screen.set_viewport_offset(2);
    assert_eq!(select.extract_selected_text(&screen), "界bc\ne\u{301}");
    assert_eq!(TerminalSelection { anchor: (0, 2), head: (0, 2) }.extract_selected_text(&screen), "界");
}

#[test]
fn terminal_keys_and_paste_preserve_data_without_allowing_early_end() {
    let modes = TerminalModes { bracketed_paste: true, app_cursor_keys: true, focus_events: true, ..TerminalModes::default() };
    for (key, mods, bytes) in [
        (Key::Up, Mods::default(), b"\x1bOA".as_slice()),
        (Key::Left, Mods { ctrl: true, ..Mods::default() }, b"\x1b[1;5D"),
        (Key::Command('c'), Mods { ctrl: true, cmd: true, ..Mods::default() }, b"\x03"),
        (Key::Text("é".to_owned()), Mods { alt: true, ..Mods::default() }, b"\x1b\xc3\xa9"),
        (Key::Enter, Mods::default(), b"\r"),
        (Key::Backspace, Mods::default(), b"\x7f"),
        (Key::Tab, Mods::default(), b"\t"),
        (Key::Function(4), Mods::default(), b"\x1bOS"),
        (Key::Function(24), Mods::default(), b"\x1b[24;2~"),
    ] {
        assert_eq!(encode_key(&KeyEvent { key, mods }, modes), bytes);
    }
    assert_eq!(encode_key(&KeyEvent::from(Key::Up), TerminalModes::default()), b"\x1b[A");
    assert_eq!(encode_focus(true, modes), b"\x1b[I");
    assert_eq!(encode_focus(false, modes), b"\x1b[O");
    assert!(encode_focus(true, TerminalModes::default()).is_empty());
    assert_eq!(encode_paste("a\x1b[201~β\u{009b}201~c\r\n", modes), b"\x1b[200~a\xce\xb2c\r\n\x1b[201~");
    assert_eq!(encode_paste("\x1b[20\x1b[201~1~", modes), b"\x1b[200~[201~\x1b[201~");
    assert_eq!(encode_paste("a\x1b[201~", TerminalModes::default()), b"a\x1b[201~");
}

struct BorrowedScreen {
    lines: [&'static str; 2],
    row_versions: [u64; 2],
    reads: [Cell<u32>; 2],
}

impl TerminalScreen for BorrowedScreen {
    fn cols(&self) -> u16 { 4 }
    fn rows(&self) -> u16 { 2 }
    fn scrollback_len(&self) -> usize { 0 }
    fn viewport_offset(&self) -> usize { 0 }
    fn generation(&self) -> u64 { self.row_versions.iter().sum() }
    fn row_digest(&self, y: u16) -> u64 { self.row_versions[usize::from(y)] }
    fn cursor(&self) -> Option<TerminalCursor> { None }
    fn modes(&self) -> TerminalModes { TerminalModes::default() }
    fn line_text(&self, y: u16) -> Cow<'_, str> { Cow::Borrowed(self.lines[usize::from(y)]) }

    fn cell(&self, y: u16, col: u16) -> TerminalCell<'_> {
        let i = usize::from(y);
        self.reads[i].set(self.reads[i].get() + 1);
        if i == 0 && col == 0 {
            return TerminalCell { ch: 'e', grapheme: self.lines[0].get(..3), ..TerminalCell::default() };
        }
        let skip = if i == 0 { usize::from(col) + 1 } else { usize::from(col) };
        let ch = self.lines[i].chars().nth(skip).unwrap_or(' ');
        TerminalCell { ch, ..TerminalCell::default() }
    }
}

struct App<S> {
    screen: S,
    view: TerminalViewState,
    input: Vec<Vec<u8>>,
    resize: Vec<(u16, u16)>,
}

fn app<S>(screen: S) -> App<S> {
    App { screen, view: TerminalViewState::default(), input: Vec::new(), resize: Vec::new() }
}

fn borrowed_view(s: &App<BorrowedScreen>, cx: &mut Cx<App<BorrowedScreen>>) -> El {
    let kit = Kit::for_cx(cx.system_dark(), cx);
    TerminalView::new("term", |s: &App<BorrowedScreen>| &s.screen, |s| &s.view)
        .label("Console")
        .build(s, cx, &kit)
}

fn terminal_text(app: &TestApp<App<BorrowedScreen>>) -> Vec<String> {
    let tree = app.runtime().accessibility_tree();
    let (_, terminal) = tree.nodes.iter().find(|(_, node)| node.role() == Role::Terminal).expect("terminal role");
    assert_eq!(terminal.label(), Some("Console"));
    terminal.children().iter().map(|id| {
        let (_, text) = tree.nodes.iter().find(|(node_id, _)| node_id == id).expect("row");
        assert_eq!(text.role(), Role::TextRun);
        text.value().expect("visible terminal text").to_owned()
    }).collect()
}

#[test]
fn a_borrowed_screen_only_rebuilds_a_damaged_row_and_exposes_terminal_text() {
    let screen = BorrowedScreen { lines: ["e\u{301}cho", "old"], row_versions: [10, 20], reads: Default::default() };
    let mut app = TestApp::new((180.0, 90.0), app(screen), borrowed_view);
    app.settle();
    assert_eq!(terminal_text(&app), ["e\u{301}cho\n", "old"]);
    let reads = app.state().screen.reads.each_ref().map(Cell::get);
    assert!(reads.iter().all(|n| *n >= 4));
    app.state_mut().screen.lines[1] = "new";
    app.state_mut().screen.row_versions[1] += 1;
    app.runtime_mut().invalidate();
    app.settle();
    assert_eq!(terminal_text(&app), ["e\u{301}cho\n", "new"]);
    assert_eq!(app.state().screen.reads.each_ref().map(Cell::get), [reads[0], reads[1] + 4]);
    for _ in 0..120 {
        assert!(!app.tick(), "a settled terminal requests no frames");
    }
    assert_eq!(app.runtime().wake_deadline(), None);
    assert_eq!(app.state().screen.reads.each_ref().map(Cell::get), [reads[0], reads[1] + 4]);
}

fn buffer_terminal() -> TerminalView<App<TerminalGridBuffer>> {
    TerminalView::new("term", |s: &App<TerminalGridBuffer>| &s.screen, |s| &s.view)
        .on_input(|s, bytes, _| s.input.push(bytes))
        .on_scroll(|s, offset, _| s.screen.set_viewport_offset(offset))
        .on_resize(|s, cols, rows, _| s.resize.push((cols, rows)))
}

fn buffer_view(s: &App<TerminalGridBuffer>, cx: &mut Cx<App<TerminalGridBuffer>>) -> El {
    let kit = Kit::for_cx(cx.system_dark(), cx);
    buffer_terminal().build(s, cx, &kit)
}

#[test]
fn drive_selection_copy_paste_focus_wheel_and_resize() {
    let mut screen = TerminalGridBuffer::new(4, 2, 10, 4096);
    screen.write(b"\x1b[?1;1004;2004h0000\r\n0123\r\n4567");
    let mut app = TestApp::new((180.0, 90.0), app(screen), buffer_view);
    let clipboard = hobel::clipboard::memory();
    app.runtime_mut().use_clipboard(&clipboard);
    app.runtime_mut().window_focus(true);
    app.settle();
    assert_eq!(app.state().resize.len(), 1);
    app.runtime_mut().set_viewport((240.0, 150.0), 2.0);
    app.settle();
    let [before, after] = app.state().resize.as_slice() else {
        panic!("expected one resize for each viewport, got {:?} at {:?}", app.state().resize, app.key("term").rect)
    };
    assert!(before.0 < after.0 && before.1 < after.1);

    app.drag((1.0, 1.0), (150.0, 1.0), 3);
    let s = app.state();
    let selection = s.view.selection(&s.screen).expect("drag selects across cells");
    assert_eq!(selection.extract_selected_text(&s.screen), "0123");
    app.press_key_with_mods(Key::Command('c'), Mods { ctrl: true, cmd: true, shift: true, ..Mods::default() });
    app.settle();
    assert_eq!(clipboard.text().as_deref().map(String::as_str), Some("0123"));
    clipboard.set_text("one\x1b[201~two");
    app.press_key_with_mods(Key::Command('v'), Mods { ctrl: true, cmd: true, shift: true, ..Mods::default() });
    app.press_key(Key::Up);
    app.settle();
    assert!(app.state().input.iter().any(|b| b == b"\x1b[200~onetwo\x1b[201~"));
    assert!(app.state().input.iter().any(|b| b == b"\x1bOA"));
    app.runtime_mut().paste("native".to_owned());
    app.settle();
    assert_eq!(app.state().input.last().unwrap(), b"\x1b[200~native\x1b[201~");
    assert_eq!(app.state().input[0], b"\x1b[I");
    app.runtime_mut().window_focus(false);
    app.settle();
    assert_eq!(app.state().input.last().unwrap(), b"\x1b[O");

    app.runtime_mut().wheel_event(WheelEvent::new(0.0, 30.0).at(4.0, 4.0));
    app.settle();
    assert_eq!(app.state().screen.viewport_offset(), 1);
    assert_eq!(app.state().screen.line_text(0), "0000");
    assert!(!app.tick());
}

#[test]
fn embedding_root_forwards_host_focus_and_paste() {
    let mut screen = TerminalGridBuffer::new(4, 2, 0, 0);
    screen.write(b"\x1b[?1004;2004h");
    let mut app = TestApp::new((180.0, 90.0), app(screen), |s, cx| {
        hobel::el().w_full().h_full().child(buffer_view(s, cx))
            .on_window_focus(|s, focused, tx| buffer_terminal().window_focus(s, focused, tx))
            .on_paste(|s, text, tx| buffer_terminal().paste(s, text, tx))
    });
    app.runtime_mut().window_focus(true);
    app.settle();
    app.tap_point(4.0, 4.0);
    app.runtime_mut().window_focus(false);
    app.runtime_mut().paste("not focused".to_owned());
    app.settle();
    app.runtime_mut().window_focus(true);
    app.runtime_mut().paste("nested".to_owned());
    app.settle();
    let sent: Vec<_> = app.state().input.iter().map(Vec::as_slice).collect();
    assert_eq!(sent, [b"\x1b[I".as_slice(), b"\x1b[O", b"\x1b[I", b"\x1b[200~nested\x1b[201~"]);
}
