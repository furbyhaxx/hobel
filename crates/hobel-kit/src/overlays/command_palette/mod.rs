//! Searchable modal over an application command registry.
#![forbid(unsafe_code)]

mod state;
mod view;

pub use state::CommandPaletteEffect;
pub use state::CommandPaletteEvent;
pub use state::CommandPalettePhase;
pub use state::CommandPaletteState;
pub use view::CommandPalette;
pub use view::CommandPaletteItem;

#[cfg(test)]
mod palette_tests;
