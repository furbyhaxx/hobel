use super::{Cx, Runtime, RuntimeCore};
use crate::Rect;
use std::rc::Rc;

/// Opening state of a folding display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoldPosture {
    /// Both sides lie in the same plane.
    Flat,
    /// The display is bent, as in book or tabletop mode.
    HalfOpened,
}

/// Direction of a fold in the current window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoldOrientation {
    /// Runs top to bottom, with panes on the left and right.
    Vertical,
    /// Runs left to right, with panes above and below.
    Horizontal,
}

/// A folding crease or physical hinge intersecting the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayFeature {
    /// Window-relative logical points. A crease can have zero width or height.
    pub bounds: Rect,
    /// Direction of the hinge or crease.
    pub orientation: FoldOrientation,
    /// Current opening state.
    pub posture: FoldPosture,
    /// Whether to lay out the two sides as separate panes, even for a zero-width fold.
    pub is_separating: bool,
    /// Whether the feature covers pixels that cannot display content.
    pub occludes: bool,
}

impl<S> Cx<S> {
    /// Folds and hinges in this window, empty when none are reported. Changes invalidate
    /// the view and its memos independently of window resizing and safe-area insets.
    ///
    /// Split at both edges of a separating hinge so neither pane covers it:
    /// ```
    /// use hobel::{Cx, El, FoldOrientation, col, el, row};
    /// fn view(_: &(), cx: &mut Cx<()>) -> El {
    ///     let (w, h) = cx.window_size();
    ///     let Some(fold) = cx.display_features().iter().find(|f| f.is_separating) else {
    ///         return el().size(w, h);
    ///     };
    ///     let b = fold.bounds;
    ///     match fold.orientation {
    ///         FoldOrientation::Vertical => row().gap(b.w)
    ///             .child(el().size(b.x, h)).child(el().size(w - b.right(), h)),
    ///         FoldOrientation::Horizontal => col().gap(b.h)
    ///             .child(el().size(w, b.y)).child(el().size(w, h - b.bottom())),
    ///     }
    /// }
    /// ```
    pub fn display_features(&self) -> &[DisplayFeature] {
        self.core.display_features.as_deref().unwrap_or_default()
    }

    /// `None` without folds, `HalfOpened` if any fold is bent, otherwise `Flat`.
    pub fn fold_posture(&self) -> Option<FoldPosture> {
        let features = self.display_features();
        features.first()?;
        if features.iter().any(|f| f.posture == FoldPosture::HalfOpened) {
            Some(FoldPosture::HalfOpened)
        } else {
            Some(FoldPosture::Flat)
        }
    }
}

impl<S: 'static> Runtime<S> {
    /// Replaces the window's logical folds and hinges. Pass an empty vector to clear them.
    pub fn set_display_features(&mut self, features: Vec<DisplayFeature>) {
        let core = self.core_mut();
        if core.host.display_features.as_deref().unwrap_or_default() != features {
            core.set_display_features((!features.is_empty()).then(|| features.into()));
        }
    }
}

impl RuntimeCore {
    pub(crate) fn set_display_features(&mut self, features: Option<Rc<[DisplayFeature]>>) {
        if self.host.display_features != features {
            self.host.display_features = features;
            self.host.languages_gen = self.host.languages_gen.wrapping_add(1);
            self.commit.step_insets();
        }
    }
}
