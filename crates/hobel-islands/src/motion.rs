use crate::IslandsTheme;
use hobel::{Anim, Edge, El, MotionIntent, Spring, SpringPair, Transition, Tx, tok};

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
    // A modal's ancestors can still crossfade even when its own transition is none.
    pub(crate) fn commit_presence(self, tx: &mut Tx) {
        if self.immediate_presence() {
            tx.instant();
        }
    }

    pub(crate) fn presence(self, surface: El) -> El {
        if self.immediate_presence() {
            surface
                .instant_changes()
                .motion_intent(MotionIntent::CUT | MotionIntent::STEP)
        } else {
            surface
        }
    }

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
            IslandsTransition::Drawer | IslandsTransition::Sheet => {
                let edge = if role == IslandsTransition::Drawer {
                    Edge::Leading
                } else {
                    Edge::Bottom
                };
                let spring = self.spring(role);
                let mut slide = Transition::move_edge(edge)
                    .springs(SpringPair::new(spring, spring))
                    .fade_last(0.02);
                slide.insertion.opacity = 0.;
                slide.insertion.opacity_window = (0., 0.2);
                slide
            }
            IslandsTransition::DockMorph => Transition::opacity().springs(tok::motion::pair::SNAP),
            IslandsTransition::Overlay | IslandsTransition::SplitReflow => Transition::opacity(),
        }
    }
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;
