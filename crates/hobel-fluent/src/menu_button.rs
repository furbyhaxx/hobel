//! Fluent command menu triggers and split actions.

use std::rc::Rc;

use hobel::{Cx, El, Tx, row};
use hobel_kit::{CommandSet, Menu};

use crate::{Button, ButtonAppearance, FluentTheme, FluentTransition};

/// Opens a menu of shared application commands.
pub struct MenuButton<'a, S> {
    key: String,
    label: String,
    commands: &'a CommandSet<S>,
    items: &'a [&'a str],
    appearance: ButtonAppearance,
    disabled: bool,
    open: bool,
    icon_only: bool,
}

impl<'a, S: 'static> MenuButton<'a, S> {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        commands: &'a CommandSet<S>,
        items: &'a [&'a str],
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            commands,
            items,
            appearance: ButtonAppearance::Secondary,
            disabled: false,
            open: false,
            icon_only: false,
        }
    }

    pub fn appearance(mut self, appearance: ButtonAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Mount the menu in the window's overlay layer. The caller owns its open state.
    pub fn build(
        self,
        state: &S,
        cx: &Cx<S>,
        theme: &FluentTheme,
        layer: &mut Vec<El>,
        toggle: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> El {
        let trigger_key = format!("{}-button", self.key);
        let commands: Vec<_> = self
            .items
            .iter()
            .filter_map(|id| self.commands.get(id))
            .collect();
        let disabled = self.disabled || commands.is_empty();
        let open = self.open && !disabled;
        let toggle = Rc::new(toggle);
        let change = Rc::clone(&toggle);
        let button = Button::new(&trigger_key, &self.label)
            .appearance(self.appearance)
            .disabled(disabled);
        let button = if self.icon_only {
            button.icon_only(&hobel_icons::CHEVRON_DOWN)
        } else {
            button.icon(&hobel_icons::CHEVRON_DOWN)
        };
        let trigger = button.build(theme, move |s, tx| change(s, !open, tx));
        let close = move |s: &mut S, tx: &mut Tx| {
            toggle(s, false, tx);
            tx.return_focus(trigger_key.clone(), tx.by_keys());
        };
        let mut menu = Menu::new(&self.key)
            .presence(Some(theme.transition(FluentTransition::Overlay)))
            .label(self.label)
            .trigger(trigger)
            .open(open)
            .gutter(4.0)
            .padding(4.0)
            .on_close_tx(close.clone());
        if open {
            for command in commands {
                menu = menu.item(command.menu_item(
                    state,
                    format!("{}-command-{}", self.key, command.id()),
                    close.clone(),
                ));
            }
        }
        menu.build(&theme.kit(cx.system_dark()), layer)
    }
}

/// A default action and a separately focusable menu of alternate actions.
pub struct SplitButton<'a, S> {
    primary: Button,
    menu: MenuButton<'a, S>,
}

impl<'a, S: 'static> SplitButton<'a, S> {
    pub fn new(primary: Button, mut menu: MenuButton<'a, S>) -> Self {
        menu.icon_only = true;
        Self { primary, menu }
    }

    pub fn build(
        self,
        state: &S,
        cx: &Cx<S>,
        theme: &FluentTheme,
        layer: &mut Vec<El>,
        action: impl Fn(&mut S, &mut Tx) + 'static,
        toggle: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> El {
        row()
            .gap(1.0)
            .items_center()
            .child(self.primary.build(theme, action))
            .child(self.menu.build(state, cx, theme, layer, toggle))
    }
}
