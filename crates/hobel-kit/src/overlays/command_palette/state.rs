//! Query and selection transitions, independent of the view and command dispatch.

use hobel::{TextEdit, machine::Effects};

/// The command palette's current phase.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CommandPalettePhase {
    /// No palette is mounted.
    #[default]
    Closed,
    /// The palette owns modal focus and navigation.
    Open {
        /// Element to refocus when the palette is dismissed.
        return_focus: Option<String>,
        /// Category filter; `None` shows all commands.
        active_category: Option<String>,
        /// Position among enabled results, in ranked order.
        selected: usize,
    },
}

/// A keyboard, filter, or dismissal transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandPaletteEvent<'a> {
    /// The query text has changed.
    Edited,
    /// Narrow results to this category, or show all when `None`.
    Category(Option<&'a str>),
    /// Move to the next enabled result, wrapping at the end.
    Next(usize),
    /// Move to the previous enabled result, wrapping at the start.
    Previous(usize),
    /// Dismiss the modal.
    Dismiss,
}

/// A host action resulting from a palette transition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandPaletteEffect {
    /// Return keyboard focus to this element after closing.
    RestoreFocus(String),
}

/// Draft query and modal phase owned by the app.
#[derive(Clone, Debug, Default)]
pub struct CommandPaletteState {
    /// Single-line query editor, including its IME state.
    pub query: TextEdit,
    phase: CommandPalettePhase,
}

impl CommandPaletteState {
    /// Returns the current modal phase.
    pub fn phase(&self) -> &CommandPalettePhase {
        &self.phase
    }

    /// Opens with a fresh query and remembers the trigger's focus key.
    pub fn open(&mut self, return_focus: Option<String>) {
        if matches!(self.phase, CommandPalettePhase::Closed) {
            self.query = TextEdit::default();
            self.query.focused = true;
            self.phase = CommandPalettePhase::Open { return_focus, active_category: None, selected: 0 };
        }
    }

    /// Closes and returns a focus restoration effect if a trigger was saved.
    #[must_use]
    pub fn close(&mut self) -> Effects<CommandPaletteEffect> {
        self.step(CommandPaletteEvent::Dismiss)
    }

    /// Applies one transition. Navigation events carry the live number of enabled results.
    pub fn step(&mut self, event: CommandPaletteEvent<'_>) -> Effects<CommandPaletteEffect> {
        let CommandPalettePhase::Open { active_category, selected, .. } = &mut self.phase else {
            return Effects::none();
        };
        match event {
            CommandPaletteEvent::Edited => *selected = 0,
            CommandPaletteEvent::Category(category) => {
                if active_category.as_deref() != category {
                    *active_category = category.map(str::to_owned);
                    *selected = 0;
                }
            }
            CommandPaletteEvent::Next(count) if count > 0 => {
                *selected = ((*selected).min(count - 1) + 1) % count;
            }
            CommandPaletteEvent::Previous(count) if count > 0 => {
                let at = (*selected).min(count - 1);
                *selected = if at == 0 { count - 1 } else { at - 1 };
            }
            CommandPaletteEvent::Next(_) | CommandPaletteEvent::Previous(_) => *selected = 0,
            CommandPaletteEvent::Dismiss => {
                self.query.focused = false;
                self.query.cancel_composition();
                if let CommandPalettePhase::Open { return_focus: Some(key), .. } = std::mem::take(&mut self.phase) {
                    return Effects::one(CommandPaletteEffect::RestoreFocus(key));
                }
            }
        }
        Effects::none()
    }
}
