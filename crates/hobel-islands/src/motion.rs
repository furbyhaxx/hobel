use crate::IslandsTheme;
use hobel::{Anim, Edge, Spring, Transition, tok};

/// Motion roles shared by desktop and touch skins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IslandsTransition {
    /// Floating menu or popover.
    Overlay,
    /// Leading navigation drawer.
    Drawer,
    /// Bottom sheet.
    Sheet,
    /// Changing the contents or height of a dock.
    DockMorph,
    /// Resizing or maximising a pane.
    SplitReflow,
}

impl IslandsTheme {
    /// Whether all presence and layout changes must be instantaneous.
    pub const fn immediate_presence(&self) -> bool {
        self.is_reduced_motion() || self.is_forced_colors()
    }

    /// Spring for an animated value or layout change.
    pub fn spring(&self, role: IslandsTransition) -> Spring {
        if self.immediate_presence() {
            return Spring::NONE;
        }
        match role {
            IslandsTransition::Overlay => tok::motion::SNAP,
            _ => tok::motion::REFLOW,
        }
    }

    /// Curve for a value changing under this theme.
    pub fn animation(&self, role: IslandsTransition) -> Anim {
        self.spring(role).into()
    }

    /// Insertion and removal effects; layout motion uses the matching spring.
    pub fn transition(&self, role: IslandsTransition) -> Transition {
        if self.immediate_presence() {
            return Transition::none();
        }
        match role {
            IslandsTransition::Drawer => Transition::move_edge(Edge::Leading),
            IslandsTransition::Sheet => Transition::move_edge(Edge::Bottom),
            IslandsTransition::Overlay
            | IslandsTransition::DockMorph
            | IslandsTransition::SplitReflow => Transition::opacity(),
        }
    }
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;
