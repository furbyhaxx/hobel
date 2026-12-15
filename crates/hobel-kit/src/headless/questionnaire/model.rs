//! Questionnaire definitions, review validation, and per-step drafts.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use hobel::TextEdit;
use hobel::machine::Effects;

use super::keyboard::{FocusTarget, QuestionnaireEffect, QuestionnaireEvent, StepDirection};

/// The answer format for one question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestionKind {
    /// At most one choice or custom answer.
    Single,
    /// Any number of choices, optionally including a custom answer.
    Multi,
    /// A free-text answer, with no option selection.
    Text,
}

/// One choice in a single- or multiple-answer question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionOption {
    /// Stable identifier, unique within the question.
    pub id: String,
    /// Visible and accessible name.
    pub label: String,
    /// Optional explanatory text below the label.
    pub detail: Option<String>,
    /// Whether the skin should mark this option as recommended, without selecting it.
    pub recommended: bool,
    /// Whether the host supplies content for an expandable preview.
    pub has_preview: bool,
}

/// One question and the choices in display order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// Visible prompt and accessible group name.
    pub label: String,
    /// Answer format.
    pub kind: QuestionKind,
    /// Whether the user must provide an answer before submitting.
    pub required: bool,
    /// Whether a choice question also accepts a custom text answer.
    pub allow_custom: bool,
    /// The choices in display order. Text questions have no choices.
    pub options: Vec<QuestionOption>,
}

impl Question {
    /// Whether this question exposes a text answer editor.
    pub const fn accepts_text(&self) -> bool {
        self.allow_custom || matches!(self.kind, QuestionKind::Text)
    }
}

/// An invalid questionnaire definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestionnaireModelError {
    /// A choice identifier occurs more than once within one question.
    DuplicateOptionId {
        /// Zero-based question index.
        question: usize,
        /// The repeated identifier.
        id: String,
    },
    /// More than one choice is marked recommended in this question.
    MultipleRecommendations {
        /// Zero-based question index.
        question: usize,
    },
    /// A text question declares choices.
    OptionsForText {
        /// Zero-based question index.
        question: usize,
    },
}

impl fmt::Display for QuestionnaireModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateOptionId { question, id } => write!(f, "question {question} repeats option ID {id:?}"),
            Self::MultipleRecommendations { question } => write!(f, "question {question} recommends multiple options"),
            Self::OptionsForText { question } => write!(f, "text question {question} declares options"),
        }
    }
}

impl std::error::Error for QuestionnaireModelError {}

/// The validated, immutable definition shared by all steps of a questionnaire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionnaireModel {
    questions: Vec<Question>,
}

impl QuestionnaireModel {
    /// Validates the option identifiers and recommendations in each question.
    pub fn new(questions: Vec<Question>) -> Result<Self, QuestionnaireModelError> {
        for (question, definition) in questions.iter().enumerate() {
            if matches!(definition.kind, QuestionKind::Text) && !definition.options.is_empty() {
                return Err(QuestionnaireModelError::OptionsForText { question });
            }
            let mut ids = BTreeSet::new();
            let mut recommendations = 0;
            for option in &definition.options {
                if !ids.insert(option.id.as_str()) {
                    return Err(QuestionnaireModelError::DuplicateOptionId { question, id: option.id.clone() });
                }
                recommendations += usize::from(option.recommended);
                if recommendations > 1 {
                    return Err(QuestionnaireModelError::MultipleRecommendations { question });
                }
            }
        }
        Ok(Self { questions })
    }

    /// Questions in step-tab order, not including the final Review tab.
    pub fn questions(&self) -> &[Question] {
        &self.questions
    }
}

/// An active question or the mandatory final review.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A zero-based index into [`QuestionnaireModel::questions`].
    Question(usize),
    /// The final review and submission step.
    Review,
}

/// A failed answer check, located by its zero-based question index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionError {
    /// The affected question, in display order.
    pub question: usize,
    /// Why the current answer cannot be submitted.
    pub issue: QuestionIssue,
}

/// One reason a draft answer cannot be submitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestionIssue {
    /// No effective answer was supplied for a required question.
    MissingAnswer,
    /// A single-answer question has multiple effective choices.
    MultipleSelections,
    /// A supplied identifier is not an option of this question.
    UnknownOption(String),
    /// A text question has one or more option selections.
    OptionsForText,
}

/// Editable data for one question; independently retained when switching steps.
pub struct QuestionDraft {
    /// Distinct selected identifiers. Imported values are checked again on submission.
    pub selected_option_ids: BTreeSet<String>,
    custom_text: Option<TextEdit>,
    option_notes: BTreeMap<String, TextEdit>,
    open_option_notes: BTreeSet<String>,
    expanded_previews: BTreeSet<String>,
    highlighted: Option<usize>,
    scroll: Scroll,
}

impl QuestionDraft {
    fn new(question: &Question) -> Self {
        Self {
            selected_option_ids: BTreeSet::new(),
            custom_text: question.accepts_text().then(|| TextEdit::new("")),
            option_notes: BTreeMap::new(),
            open_option_notes: BTreeSet::new(),
            expanded_previews: BTreeSet::new(),
            highlighted: (!question.options.is_empty()).then_some(0),
            scroll: Scroll::default(),
        }
    }

    /// The custom answer editor when the question accepts text.
    pub fn custom_text(&self) -> Option<&TextEdit> {
        self.custom_text.as_ref()
    }

    /// The editable custom answer when the question accepts text.
    pub fn custom_text_mut(&mut self) -> Option<&mut TextEdit> {
        self.custom_text.as_mut()
    }

    /// All option note drafts, including those whose editors are collapsed.
    pub fn option_notes(&self) -> &BTreeMap<String, TextEdit> {
        &self.option_notes
    }

    /// The option note editor, if one has been opened for this choice.
    pub fn option_note_mut(&mut self, id: &str) -> Option<&mut TextEdit> {
        self.option_notes.get_mut(id)
    }

    /// Whether the note editor for this option is expanded.
    pub fn option_note_open(&self, id: &str) -> bool {
        self.open_option_notes.contains(id)
    }

    /// The identifiers of options whose preview panels are expanded.
    pub fn expanded_previews(&self) -> &BTreeSet<String> {
        &self.expanded_previews
    }
}

#[derive(Default)]
struct Scroll {
    offset_pt: f32,
    content_height_pt: f32,
    viewport_height_pt: f32,
}

impl Scroll {
    fn set(&mut self, offset_pt: f32) -> f32 {
        let max = (self.content_height_pt - self.viewport_height_pt).max(0.0);
        self.offset_pt = offset_pt.max(0.0).min(max);
        self.offset_pt
    }
}

#[derive(PartialEq, Eq)]
enum NoteVisibility {
    Collapsed,
    Expanded,
}

/// The questionnaire interaction machine and the drafts for all its steps.
pub struct QuestionnaireState {
    model: QuestionnaireModel,
    drafts: Vec<QuestionDraft>,
    step: Step,
    focus: FocusTarget,
    form_note_visibility: NoteVisibility,
    form_note: TextEdit,
    review_scroll: Scroll,
}

impl QuestionnaireState {
    /// Starts on the first question, or Review when there are no questions.
    pub fn new(model: QuestionnaireModel) -> Self {
        let drafts: Vec<_> = model.questions.iter().map(QuestionDraft::new).collect();
        let (step, focus) = if drafts.is_empty() {
            (Step::Review, FocusTarget::ReviewSubmit)
        } else {
            (Step::Question(0), FocusTarget::OptionList)
        };
        Self {
            model,
            drafts,
            step,
            focus,
            form_note_visibility: NoteVisibility::Collapsed,
            form_note: TextEdit::new(""),
            review_scroll: Scroll::default(),
        }
    }

    /// The questionnaire definition used by this draft.
    pub fn model(&self) -> &QuestionnaireModel {
        &self.model
    }

    /// The current tab.
    pub const fn current_step(&self) -> Step {
        self.step
    }

    /// The logical target that owns keyboard input inside the dock.
    pub fn focus(&self) -> &FocusTarget {
        &self.focus
    }

    /// The stored draft for the question at `index`.
    pub fn draft(&self, index: usize) -> Option<&QuestionDraft> {
        self.drafts.get(index)
    }

    /// The editable draft for the question at `index`.
    pub fn draft_mut(&mut self, index: usize) -> Option<&mut QuestionDraft> {
        self.drafts.get_mut(index)
    }

    /// The whole-form note, even while its editor is collapsed.
    pub fn form_note(&self) -> &TextEdit {
        &self.form_note
    }

    /// The whole-form note's editable buffer.
    pub fn form_note_mut(&mut self) -> &mut TextEdit {
        &mut self.form_note
    }

    /// Whether the whole-form note editor is expanded.
    pub fn form_note_open(&self) -> bool {
        self.form_note_visibility == NoteVisibility::Expanded
    }

    /// The highlighted option index on the active question, if it has choices.
    pub fn highlighted_option(&self) -> Option<usize> {
        self.current_question().and_then(|index| self.drafts[index].highlighted)
    }

    /// The active tab's continuous scroll offset, in points.
    pub fn scroll_offset_pt(&self) -> f32 {
        match self.step {
            Step::Question(index) => self.drafts[index].scroll.offset_pt,
            Step::Review => self.review_scroll.offset_pt,
        }
    }

    /// Updates the active tab's measured dimensions and clamps its existing scroll offset.
    pub fn set_scroll_bounds(&mut self, content_height_pt: f32, viewport_height_pt: f32) -> f32 {
        let scroll = self.scroll_mut();
        scroll.content_height_pt = content_height_pt.max(0.0);
        scroll.viewport_height_pt = viewport_height_pt.max(0.0);
        scroll.set(scroll.offset_pt)
    }

    /// Sets an absolute scroll offset, clamped to the active tab's measured scroll range.
    pub fn set_scroll_offset_pt(&mut self, offset_pt: f32) -> f32 {
        self.scroll_mut().set(offset_pt)
    }

    /// Scrolls by a point delta, without snapping to option boundaries.
    pub fn scroll_by(&mut self, delta_pt: f32) -> f32 {
        let scroll = self.scroll_mut();
        scroll.set(scroll.offset_pt + delta_pt)
    }

    /// Shows the measured rectangle with the smallest possible scroll adjustment.
    ///
    /// Supply a child rectangle to reveal a focused editor below a tall preview. For an
    /// oversized rectangle, leave the offset alone while the viewport lies anywhere inside it.
    pub fn ensure_rect_visible(&mut self, item_top_pt: f32, item_height_pt: f32, viewport_height_pt: f32) -> f32 {
        let scroll = self.scroll_mut();
        scroll.viewport_height_pt = viewport_height_pt.max(0.0);
        let far_edge = item_top_pt + item_height_pt.max(0.0) - scroll.viewport_height_pt;
        let near = item_top_pt.min(far_edge);
        let far = item_top_pt.max(far_edge);
        scroll.set(scroll.offset_pt.max(near).min(far))
    }

    fn scroll_mut(&mut self) -> &mut Scroll {
        match self.step {
            Step::Question(index) => &mut self.drafts[index].scroll,
            Step::Review => &mut self.review_scroll,
        }
    }

    /// Checks every question for Review and reports all issues in question order.
    pub fn validate_for_submit(&self) -> Result<(), Vec<QuestionError>> {
        let mut errors = Vec::new();
        for (question, (definition, draft)) in self.model.questions.iter().zip(&self.drafts).enumerate() {
            let mut push = |issue| errors.push(QuestionError { question, issue });
            let text = draft.custom_text().is_some_and(|edit| !edit.text.trim().is_empty());
            if definition.kind == QuestionKind::Text {
                if !draft.selected_option_ids.is_empty() {
                    push(QuestionIssue::OptionsForText);
                }
                if definition.required && !text {
                    push(QuestionIssue::MissingAnswer);
                }
                continue;
            }
            let mut count = usize::from(text);
            for id in &draft.selected_option_ids {
                if definition.options.iter().any(|option| option.id == *id) {
                    count += 1;
                } else {
                    push(QuestionIssue::UnknownOption(id.clone()));
                }
            }
            if definition.kind == QuestionKind::Single && count > 1 {
                push(QuestionIssue::MultipleSelections);
            } else if definition.required && count == 0 {
                push(QuestionIssue::MissingAnswer);
            }
        }
        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }

    /// Applies a keyboard or pointer intent. The caller performs the resulting UI effects.
    pub fn step(&mut self, event: QuestionnaireEvent) -> Effects<QuestionnaireEffect> {
        match event {
            QuestionnaireEvent::SelectStep(step) => self.change_step(step, FocusTarget::StepTabs),
            QuestionnaireEvent::MoveStep(direction) => self.move_step(direction),
            QuestionnaireEvent::SetFocus(focus) => {
                if self.accepts_focus(&focus) {
                    self.focus = focus;
                }
                Effects::none()
            }
            QuestionnaireEvent::HighlightOption(index) => self.highlight_option(index),
            QuestionnaireEvent::ChooseOption(index) => self.choose_option(index),
            QuestionnaireEvent::ToggleOptionNote(index) => self.toggle_option_note(index),
            QuestionnaireEvent::TogglePreview(index) => self.toggle_preview(index),
            QuestionnaireEvent::ToggleFormNote => self.toggle_form_note(),
            QuestionnaireEvent::ReviewOrSubmit => {
                if let Some(editor) = self.active_editor() {
                    editor.finish_composition();
                }
                if self.step == Step::Review {
                    self.submit()
                } else {
                    self.change_step(Step::Review, FocusTarget::ReviewSubmit)
                }
            }
            QuestionnaireEvent::Submit => self.submit(),
            QuestionnaireEvent::Escape if self.focus.is_editor() => self.request_focus(FocusTarget::OptionList),
            QuestionnaireEvent::Escape => Effects::one(QuestionnaireEffect::Park),
        }
    }

    fn submit(&self) -> Effects<QuestionnaireEffect> {
        if self.step != Step::Review {
            return Effects::none();
        }
        Effects::one(match self.validate_for_submit() {
            Ok(()) => QuestionnaireEffect::Submit,
            Err(errors) => QuestionnaireEffect::SubmitBlocked(errors),
        })
    }

    pub(super) fn current_question(&self) -> Option<usize> {
        match self.step {
            Step::Question(index) => Some(index),
            Step::Review => None,
        }
    }

    pub(super) fn active_editor(&mut self) -> Option<&mut TextEdit> {
        match &self.focus {
            FocusTarget::CustomTextEdit => {
                let index = self.current_question()?;
                self.drafts[index].custom_text.as_mut()
            }
            FocusTarget::OptionNoteEdit(id) => {
                let index = match self.step {
                    Step::Question(index) => index,
                    Step::Review => return None,
                };
                self.drafts[index].option_notes.get_mut(id)
            }
            FocusTarget::FormNoteEdit => Some(&mut self.form_note),
            _ => None,
        }
    }

    fn accepts_focus(&self, focus: &FocusTarget) -> bool {
        match focus {
            FocusTarget::OptionList | FocusTarget::StepTabs => true,
            FocusTarget::ReviewSubmit => self.step == Step::Review,
            FocusTarget::FormNoteEdit => self.form_note_open(),
            FocusTarget::CustomTextEdit => {
                self.current_question().is_some_and(|index| self.drafts[index].custom_text.is_some())
            }
            FocusTarget::OptionNoteEdit(id) => {
                self.current_question().is_some_and(|index| self.drafts[index].option_note_open(id))
            }
        }
    }

    fn change_step(&mut self, step: Step, focus: FocusTarget) -> Effects<QuestionnaireEffect> {
        if (self.step == step && self.focus == focus)
            || matches!(step, Step::Question(index) if index >= self.drafts.len())
        {
            return Effects::none();
        }
        self.step = step;
        self.request_focus(focus)
    }

    fn move_step(&mut self, direction: StepDirection) -> Effects<QuestionnaireEffect> {
        use StepDirection::{Back, Next};

        let count = self.drafts.len();
        let step = match (self.step, direction) {
            (Step::Question(index), Next) if index + 1 < count => Step::Question(index + 1),
            (Step::Question(_), Next) => Step::Review,
            (Step::Question(index), Back) if index > 0 => Step::Question(index - 1),
            (Step::Review, Back) if count > 0 => Step::Question(count - 1),
            _ => return Effects::none(),
        };
        let focus = match (step, &self.focus) {
            (_, FocusTarget::StepTabs) => FocusTarget::StepTabs,
            (Step::Review, _) => FocusTarget::ReviewSubmit,
            _ => FocusTarget::OptionList,
        };
        self.change_step(step, focus)
    }

    fn request_focus(&mut self, focus: FocusTarget) -> Effects<QuestionnaireEffect> {
        self.focus = focus.clone();
        Effects::one(QuestionnaireEffect::Focus(focus))
    }

    fn highlight_option(&mut self, index: usize) -> Effects<QuestionnaireEffect> {
        if let Some(question) = self.current_question()
            && index < self.model.questions[question].options.len()
        {
            self.drafts[question].highlighted = Some(index);
            Effects::one(QuestionnaireEffect::RevealOption(index))
        } else {
            Effects::none()
        }
    }

    fn choose_option(&mut self, index: usize) -> Effects<QuestionnaireEffect> {
        let Some(question) = self.current_question() else { return Effects::none() };
        let definition = &self.model.questions[question];
        let Some(option) = definition.options.get(index) else { return Effects::none() };
        let draft = &mut self.drafts[question];
        draft.highlighted = Some(index);
        let selected = &mut draft.selected_option_ids;
        match definition.kind {
            QuestionKind::Single => {
                if selected.len() != 1 || !selected.contains(&option.id) {
                    selected.clear();
                    selected.insert(option.id.clone());
                }
            }
            QuestionKind::Multi => {
                if !selected.remove(&option.id) {
                    selected.insert(option.id.clone());
                }
            }
            QuestionKind::Text => return Effects::none(),
        }
        Effects::one(QuestionnaireEffect::RevealOption(index))
    }

    fn toggle_option_note(&mut self, index: usize) -> Effects<QuestionnaireEffect> {
        let Some(question) = self.current_question() else { return Effects::none() };
        let Some(option) = self.model.questions[question].options.get(index) else { return Effects::none() };
        let draft = &mut self.drafts[question];
        draft.highlighted = Some(index);
        if draft.open_option_notes.remove(&option.id) {
            self.request_focus(FocusTarget::OptionList)
        } else {
            if !draft.option_notes.contains_key(&option.id) {
                draft.option_notes.insert(option.id.clone(), TextEdit::new(""));
            }
            draft.open_option_notes.insert(option.id.clone());
            self.request_focus(FocusTarget::OptionNoteEdit(option.id.clone()))
        }
    }

    fn toggle_preview(&mut self, index: usize) -> Effects<QuestionnaireEffect> {
        let Some(question) = self.current_question() else { return Effects::none() };
        let Some(option) = self.model.questions[question].options.get(index) else { return Effects::none() };
        if !option.has_preview {
            return Effects::none();
        }
        let draft = &mut self.drafts[question];
        draft.highlighted = Some(index);
        if !draft.expanded_previews.remove(&option.id) {
            draft.expanded_previews.insert(option.id.clone());
        }
        Effects::one(QuestionnaireEffect::RevealOption(index))
    }

    fn toggle_form_note(&mut self) -> Effects<QuestionnaireEffect> {
        if self.form_note_open() {
            self.form_note_visibility = NoteVisibility::Collapsed;
            self.request_focus(FocusTarget::OptionList)
        } else {
            self.form_note_visibility = NoteVisibility::Expanded;
            self.request_focus(FocusTarget::FormNoteEdit)
        }
    }
}
