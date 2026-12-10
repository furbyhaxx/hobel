//! Active-descendant behavior for an editable field with a suggestion list.

use crate::list_nav::{NavAction, NavPolicy};
use hobel::machine::Effects;
use hobel::{Key, KeyEvent, TextEdit};

/// The draft and committed value belong to the caller. Only the highlighted
/// suggestion, identified by a stable option ID, lives in this machine.
#[derive(Clone, Debug, Default)]
pub enum SuggestionState {
    #[default]
    Closed,
    Open {
        highlight: Option<String>,
    },
}

pub enum SuggestionEvent<'id> {
    Edit { show: bool },
    Highlight(&'id str),
    Dismiss,
    Key { action: NavAction, repeat: bool },
    Choose(&'id str),
}

#[derive(Debug, PartialEq, Eq)]
pub enum SuggestionEffect<'a> {
    Reveal(&'a str),
    Choose(&'a str),
    SubmitDraft,
    Dismissed,
}

impl SuggestionState {
    /// Decode navigation keys only when the editor is outside IME composition.
    pub fn key_action(edit: &TextEdit, key: &KeyEvent, page: usize) -> Option<NavAction> {
        if edit.preedit().is_some() || key.mods != Default::default() && matches!(key.key, Key::Enter | Key::Escape) {
            return None;
        }
        NavPolicy::search_list(edit.text.is_empty()).decode(key, page)
    }

    pub fn is_open(&self) -> bool {
        matches!(self, Self::Open { .. })
    }

    /// Resolve against the current, ordered enabled IDs. Removed or disabled
    /// highlights fall back to the first enabled option.
    pub fn active<'a>(&self, enabled: &[&'a str]) -> Option<&'a str> {
        let Self::Open { highlight } = self else {
            return None;
        };
        enabled.iter().copied().find(|id| Some(*id) == highlight.as_deref()).or_else(|| enabled.first().copied())
    }

    /// Return whether the field should consume the event, and any effects to
    /// apply to the popup, the app's value, or its text model.
    pub fn step<'a>(
        &mut self,
        event: SuggestionEvent<'a>,
        enabled: &[&'a str],
    ) -> (bool, Effects<SuggestionEffect<'a>>) {
        use SuggestionEffect::*;
        use SuggestionEvent as Event;

        match event {
            Event::Edit { show } => {
                *self = if show { Self::Open { highlight: None } } else { Self::Closed };
                (false, Effects::none())
            }
            Event::Highlight(id) if self.is_open() && enabled.contains(&id) => {
                *self = Self::Open { highlight: Some(id.to_owned()) };
                (false, Effects::none())
            }
            Event::Dismiss if self.is_open() => {
                *self = Self::Closed;
                (true, Effects::one(Dismissed))
            }
            Event::Choose(id) if self.is_open() && enabled.contains(&id) => {
                *self = Self::Closed;
                (true, Effects::one(Choose(id)))
            }
            Event::Key { action, repeat } => match action {
                NavAction::Escape => self.step(Event::Dismiss, enabled),
                NavAction::Activate if repeat => (true, Effects::none()),
                NavAction::Activate => {
                    if let Some(id) = self.active(enabled) {
                        self.step(Event::Choose(id), enabled)
                    } else {
                        (true, Effects::one(SubmitDraft))
                    }
                }
                NavAction::Move { step, .. } => {
                    let active = self.active(enabled);
                    let index = enabled.iter().position(|id| Some(*id) == active);
                    let target = if index.is_some() {
                        step.target(index, enabled.len(), true)
                    } else {
                        step.target(None, enabled.len(), false)
                    };
                    *self = Self::Open { highlight: target.map(|i| enabled[i].to_owned()) };
                    (true, target.map_or(Effects::none(), |i| Effects::one(Reveal(enabled[i]))))
                }
                NavAction::SelectAll => (false, Effects::none()),
            },
            _ => (false, Effects::none()),
        }
    }
}
