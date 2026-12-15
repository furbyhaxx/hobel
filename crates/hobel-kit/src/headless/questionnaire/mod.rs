//! Brand-free questionnaire drafts, keyboard routing, and priority dock arbitration.
#![forbid(unsafe_code)]

mod keyboard;
mod model;
mod queue;

pub use keyboard::{FocusTarget, QuestionnaireEffect, QuestionnaireEvent, StepDirection};
pub use model::{
    Question, QuestionDraft, QuestionError, QuestionIssue, QuestionKind, QuestionOption, QuestionnaireModel,
    QuestionnaireModelError, QuestionnaireState, Step,
};
pub use queue::{
    ActiveSlotState, DockItem, DockPriority, DockQueueEffect, DockQueueError, DockQueueEvent, DockQueueState,
};

use hobel::{El, Orientation};

/// Names the question's option container and assigns its single- or multi-choice role.
///
/// The skin supplies the children: `radio` for single choice and `checkbox` for multiple choice.
/// Place inline preview and note controls outside a radio's own accessible node.
pub fn option_group(body: El, kind: QuestionKind, label: impl Into<String>) -> El {
    let body = body.label(label);
    match kind {
        QuestionKind::Single => body.role("radiogroup").focus_group(),
        QuestionKind::Multi | QuestionKind::Text => body.role("group"),
    }
}

/// Names the horizontal step tab list without affecting its visual container.
///
/// Use [`super::Tabs`] when the skin also needs tab/panel association and focus wiring.
pub fn step_tablist(body: El, label: impl Into<String>) -> El {
    body.role("tablist").label(label).orientation(Orientation::Horizontal).focus_group()
}

/// Names the dock as a region, without making the rest of the window modal.
pub fn dock_region(body: El, label: impl Into<String>) -> El {
    body.role("region").label(label)
}

#[cfg(test)]
mod questionnaire_tests;
