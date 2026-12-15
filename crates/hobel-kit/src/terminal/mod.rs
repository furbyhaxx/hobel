//! A terminal grid widget, input encoders, and a bounded ANSI buffer.
//!
//! Keep a [`TerminalViewState`] next to your screen in application state. Pass a borrowed
//! [`TerminalScreen`] to [`TerminalView`]; the view neither owns a parser nor opens a PTY.
//! Send `on_input` bytes to your transport and apply `on_resize` and `on_scroll` to the screen.

#![forbid(unsafe_code)]

mod buffer;
mod input;
mod screen;
mod view;

#[cfg(test)]
mod terminal_tests;

pub use buffer::TerminalGridBuffer;
pub use input::encode_focus;
pub use input::encode_key;
pub use input::encode_paste;
pub use screen::CellFlags;
pub use screen::CursorShape;
pub use screen::MouseReportingMode;
pub use screen::TerminalCell;
pub use screen::TerminalColor;
pub use screen::TerminalCursor;
pub use screen::TerminalModes;
pub use screen::TerminalScreen;
pub use screen::TerminalSelection;
pub use view::TerminalView;
pub use view::TerminalViewState;
