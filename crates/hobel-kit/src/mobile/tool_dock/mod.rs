//! Compact, reorderable workspace tool bar.

mod machine;
mod view;

#[cfg(test)]
mod tool_dock_tests;

pub use machine::{ToolDockGesture, ToolDockState, move_item};
pub use view::{ToolDock, ToolDockBadge, ToolDockEvent, ToolDockItem, ToolDockPlacement};
