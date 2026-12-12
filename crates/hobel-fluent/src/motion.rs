//! Presence transitions shared across Fluent overlays and disclosure.

use hobel::{Edge, Spring, Transition, tok};

use crate::FluentTheme;

/// Transition roles for application and component surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FluentTransition {
    Overlay,
    Drawer(Edge),
    Disclosure,
}

impl FluentTheme {
    /// Whether Fluent surfaces mount and unmount immediately for this theme.
    pub fn immediate_presence(self) -> bool {
        self.reduced_motion || self.forced_colors()
    }

    /// Resolve presence motion against the window's effective motion and contrast preferences.
    pub fn transition(self, role: FluentTransition) -> Transition {
        if self.immediate_presence() {
            return Transition::none();
        }
        match role {
            FluentTransition::Overlay | FluentTransition::Disclosure => Transition::opacity(),
            FluentTransition::Drawer(direction) => {
                let mut slide = Transition::move_edge(direction).fade_last(0.02);
                slide.insertion.opacity = 0.0;
                slide.insertion.opacity_window = (0.0, 0.20);
                slide
            }
        }
    }

    /// Resolve motion for the visual feedback on a selected item.
    pub fn selection_motion(self) -> Spring {
        if self.immediate_presence() {
            Spring::NONE
        } else {
            tok::motion::SNAP
        }
    }

    /// Resolve motion for layout and paint changes within a page.
    pub fn page_motion(self) -> Spring {
        if self.immediate_presence() {
            Spring::NONE
        } else {
            tok::motion::REFLOW
        }
    }
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;
