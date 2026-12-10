//! Shared command identity, state, dispatch and overflow for app command surfaces.

use std::rc::Rc;

use hobel::{Chord, Icon, KeyEvent, Tx};

use crate::MenuItem;

/// Enabled and toggle state as observed from the current application state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandState {
    pub enabled: bool,
    pub checked: Option<bool>,
}

impl CommandState {
    pub const fn action() -> Self {
        Self { enabled: true, checked: None }
    }

    pub const fn toggle(checked: bool) -> Self {
        Self { enabled: true, checked: Some(checked) }
    }

    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.enabled = !disabled;
        self
    }
}

type Execute<S> = dyn Fn(&mut S, &mut Tx);

/// One application action shared by menu items, buttons and window shortcuts.
pub struct Command<S> {
    id: String,
    label: String,
    icon: Option<&'static Icon>,
    chord: Option<Chord>,
    status: Box<dyn Fn(&S) -> CommandState>,
    execute: Box<Execute<S>>,
}

impl<S: 'static> Command<S> {
    pub fn new(id: impl Into<String>, label: impl Into<String>, execute: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            chord: None,
            status: Box::new(|_| CommandState::action()),
            execute: Box::new(execute),
        }
    }

    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn shortcut(mut self, chord: Chord) -> Self {
        self.chord = Some(chord);
        self
    }

    pub fn state(mut self, resolve: impl Fn(&S) -> CommandState + 'static) -> Self {
        self.status = Box::new(resolve);
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn glyph(&self) -> Option<&'static Icon> {
        self.icon
    }

    pub fn chord(&self) -> Option<&Chord> {
        self.chord.as_ref()
    }

    pub fn status(&self, state: &S) -> CommandState {
        (self.status)(state)
    }

    /// Recheck the live enabled state before running a rendered command.
    pub fn invoke(&self, state: &mut S, tx: &mut Tx) -> bool {
        if !self.status(state).enabled {
            return false;
        }
        (self.execute)(state, tx);
        true
    }

    /// Present this command as a menu item. The hook dismisses its owning surface before dispatch.
    pub fn menu_item(
        self: &Rc<Self>,
        state: &S,
        key: impl Into<String>,
        dismiss: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> MenuItem {
        let status = self.status(state);
        let mut item = MenuItem::new(self.label()).key(key).disabled(!status.enabled);
        if let Some(glyph) = self.icon {
            item = item.icon(glyph);
        }
        if let Some(chord) = &self.chord {
            item = item.shortcut(chord.label());
        }
        if let Some(checked) = status.checked {
            item = item.checked(checked);
        }
        let command = Rc::clone(self);
        item.on_select_tx(move |state, tx| {
            if command.status(state).enabled {
                dismiss(state, tx);
                (command.execute)(state, tx);
            }
        })
    }
}

/// Immutable window command registry. Use unique IDs and accelerators within a registry.
pub struct CommandSet<S>(Rc<[Rc<Command<S>>]>);

impl<S> Clone for CommandSet<S> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<S: 'static> CommandSet<S> {
    pub fn new(commands: impl IntoIterator<Item = Command<S>>) -> Self {
        Self(commands.into_iter().map(Rc::new).collect())
    }

    pub fn get(&self, id: &str) -> Option<&Rc<Command<S>>> {
        self.0.iter().find(|command| command.id == id)
    }

    /// Call once from the owning window's key handler. A matching enabled accelerator
    /// consumes repeats without running the action again.
    pub fn handle_shortcut(&self, state: &mut S, event: &KeyEvent, tx: &mut Tx) -> bool {
        let command = self.0.iter().find(|command| {
            command.chord().is_some_and(|chord| chord.matches_tx(event, tx)) && command.status(state).enabled
        });
        command.is_some_and(|command| tx.key_repeat() || command.invoke(state, tx))
    }
}

/// Number of leading primary commands that fit. Reserve the overflow trigger when there is
/// a secondary command or any primary command must move into the menu. Widths include each
/// button's padding and exclude the gap between controls.
pub fn command_prefix(widths: &[f32], available: f32, gap: f32, trigger: f32, has_secondary: bool) -> usize {
    let total = widths.iter().sum::<f32>() + gap * widths.len().saturating_sub(1) as f32;
    if !has_secondary && total <= available {
        return widths.len();
    }
    let mut used = trigger;
    widths
        .iter()
        .take_while(|&&width| {
            used += gap + width;
            used <= available
        })
        .count()
}
