//! Focus-aware keyboard routing and questionnaire interaction events.

use hobel::machine::Effects;
use hobel::{Key, KeyEvent, Mods};

use super::model::{QuestionError, QuestionKind, QuestionnaireState, Step};

/// The logical focus inside the questionnaire dock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FocusTarget {
    /// The option list or the non-editor body when there are no choices.
    OptionList,
    /// The current question's free-text answer editor.
    CustomTextEdit,
    /// The note editor for an option on the current question, identified by option ID.
    OptionNoteEdit(String),
    /// The whole-form note editor.
    FormNoteEdit,
    /// The current step's tab in the tab list.
    StepTabs,
    /// The Review submit control.
    ReviewSubmit,
}

impl FocusTarget {
    pub(super) fn is_editor(&self) -> bool {
        matches!(self, Self::CustomTextEdit | Self::OptionNoteEdit(_) | Self::FormNoteEdit)
    }
}

/// Relative navigation through the questions and the final Review tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepDirection {
    /// Go to the preceding step.
    Back,
    /// Go to the following step.
    Next,
}

/// Input intents accepted by [`QuestionnaireState::step`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestionnaireEvent {
    /// Select an explicit tab, placing focus on that tab.
    SelectStep(Step),
    /// Navigate relative to the current tab.
    MoveStep(StepDirection),
    /// Report where the host moved focus (for example, after ordinary Tab traversal).
    SetFocus(FocusTarget),
    /// Highlight an option by index in the current question.
    HighlightOption(usize),
    /// Select a single option or toggle a multi option by index in the current question.
    ChooseOption(usize),
    /// Expand and focus or collapse an option's note editor without discarding it.
    ToggleOptionNote(usize),
    /// Toggle the preview for an option with a preview slot.
    TogglePreview(usize),
    /// Expand and focus or collapse the whole-form note editor without discarding it.
    ToggleFormNote,
    /// Jump to Review, or attempt submission if already there.
    ReviewOrSubmit,
    /// Attempt submission from Review only.
    Submit,
    /// Exit the inline editor, or request parking when no editor has focus.
    Escape,
}

/// Effects for the skin or dock owner to apply after a transition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestionnaireEffect {
    /// Give keyboard focus to the specified control on the current tab.
    Focus(FocusTarget),
    /// Reveal the highlighted option by its index, without snapping a tall preview.
    RevealOption(usize),
    /// Park the active questionnaire in the dock queue, retaining its draft.
    Park,
    /// The active Review has a valid draft and can be submitted.
    Submit,
    /// Submission was rejected. Keep the draft open and display the issues in Review.
    SubmitBlocked(Vec<QuestionError>),
}

impl QuestionnaireState {
    /// Routes key-down input before the focused control's default handling.
    ///
    /// Return unclaimed keys to Hobel for Tab traversal and text editing. When an editor is
    /// bound to the draft, its composition state is used in addition to the host's IME state.
    /// Dispatch Escape and Enter on initial press only; use `Tx::key_repeat` in the host
    /// to keep a held key from skipping a step or turning editor dismissal into parking.
    /// Handle the emitted effects against the skin's own focus keys and measured layout.
    pub fn handle_key(&mut self, event: &KeyEvent, ime_composing: bool) -> Effects<QuestionnaireEffect> {
        let KeyEvent { key, mods } = event;
        if *key == Key::Enter && (mods.primary() || mods.ctrl) && !mods.alt && !mods.shift {
            return self.step(QuestionnaireEvent::ReviewOrSubmit);
        }
        if *mods != Mods::default() || ime_composing || self.active_editor().is_some_and(|edit| edit.is_composing()) {
            return Effects::none();
        }
        if *key == Key::Escape {
            return self.step(QuestionnaireEvent::Escape);
        }
        match (self.focus(), key) {
            (FocusTarget::OptionList | FocusTarget::StepTabs, Key::Left) => {
                self.step(QuestionnaireEvent::MoveStep(StepDirection::Back))
            }
            (FocusTarget::OptionList | FocusTarget::StepTabs, Key::Right) => {
                self.step(QuestionnaireEvent::MoveStep(StepDirection::Next))
            }
            (FocusTarget::ReviewSubmit, Key::Enter) => self.step(QuestionnaireEvent::Submit),
            (FocusTarget::OptionList, _) => self.option_key(key),
            _ => Effects::none(),
        }
    }

    fn option_key(&mut self, key: &Key) -> Effects<QuestionnaireEffect> {
        use QuestionnaireEvent::{
            ChooseOption, HighlightOption, MoveStep, ToggleFormNote, ToggleOptionNote, TogglePreview,
        };

        if matches!(key, Key::Text(text) if text == "f") {
            return self.step(ToggleFormNote);
        }
        let Some(question) = self.current_question() else { return Effects::none() };
        let definition = &self.model().questions()[question];
        let highlighted = self.highlighted_option();
        let last = definition.options.len().checked_sub(1);
        let event = match key {
            Key::Up => highlighted.map(|index| HighlightOption(index.saturating_sub(1))),
            Key::Down => highlighted.zip(last).map(|(index, last)| HighlightOption((index + 1).min(last))),
            Key::Home => last.map(|_| HighlightOption(0)),
            Key::End => last.map(HighlightOption),
            Key::Enter => {
                if definition.kind == QuestionKind::Single
                    && let Some(index) = highlighted
                {
                    self.step(ChooseOption(index));
                }
                Some(MoveStep(StepDirection::Next))
            }
            Key::Text(text) => match text.as_bytes() {
                b" " if definition.kind == QuestionKind::Multi => highlighted.map(ChooseOption),
                b"n" => highlighted.map(ToggleOptionNote),
                b"p" => highlighted.map(TogglePreview),
                [digit @ b'1'..=b'9'] => Some(ChooseOption(usize::from(digit - b'1'))),
                _ => None,
            },
            _ => None,
        };
        event.map_or_else(Effects::none, |event| self.step(event))
    }
}
