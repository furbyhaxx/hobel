//! Presence transitions shared across Fluent overlays and disclosure.

use hobel::{Edge, Transition};

use crate::FluentTheme;

/// Transition roles for application and component surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FluentTransition {
    Overlay,
    Drawer(Edge),
    Disclosure,
}

impl FluentTheme {
    /// Resolve presence motion against the window's effective motion and contrast preferences.
    pub fn transition(self, role: FluentTransition) -> Transition {
        if self.reduced_motion || self.forced_colors() {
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
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;
