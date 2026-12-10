//! A Fluent ribbon composed of named command groups and a tab list.

use hobel::{El, Tx, col, row, text};
use hobel_kit::CommandSet;

use crate::{FluentTheme, TabBar, TabItem, command_bar::command_button};

/// A related group of commands on a ribbon tab.
pub struct RibbonGroup<'a> {
    label: &'a str,
    commands: &'a [&'a str],
}

impl<'a> RibbonGroup<'a> {
    pub fn new(label: &'a str, commands: &'a [&'a str]) -> Self {
        Self { label, commands }
    }
}

pub struct RibbonTab<'a> {
    id: &'a str,
    label: &'a str,
    groups: Vec<RibbonGroup<'a>>,
}

impl<'a> RibbonTab<'a> {
    pub fn new(id: &'a str, label: &'a str) -> Self {
        Self {
            id,
            label,
            groups: Vec::new(),
        }
    }

    pub fn group(mut self, group: RibbonGroup<'a>) -> Self {
        self.groups.push(group);
        self
    }
}

/// A tabbed set of commands. Only the active tab builds its groups.
pub struct Ribbon<'a, S> {
    key: String,
    label: String,
    commands: &'a CommandSet<S>,
    tabs: Vec<RibbonTab<'a>>,
    selected: usize,
}

impl<'a, S: 'static> Ribbon<'a, S> {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        commands: &'a CommandSet<S>,
        selected: usize,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            commands,
            tabs: Vec::new(),
            selected,
        }
    }

    pub fn tab(mut self, tab: RibbonTab<'a>) -> Self {
        self.tabs.push(tab);
        self
    }

    pub fn build(
        self,
        state: &S,
        theme: &FluentTheme,
        change: impl Fn(&mut S, usize, &str, &mut Tx) + 'static,
    ) -> El {
        let selected = self.selected.min(self.tabs.len().saturating_sub(1));
        let tabs = self.tabs.into_iter().enumerate().map(|(index, tab)| {
            let item = TabItem::new(tab.id, tab.label);
            if index != selected {
                return item;
            }
            let groups = tab.groups.into_iter().enumerate().map(|(i, group)| {
                let prefix = format!("{}-{}-{i}", self.key, tab.id);
                let items = group
                    .commands
                    .iter()
                    .filter_map(|id| self.commands.get(id))
                    .map(|command| {
                        command_button(
                            format!("{prefix}-{}", command.id()),
                            command,
                            state,
                            theme,
                            None,
                        )
                    });
                col()
                    .min_w(0.0)
                    .max_w_frac(1.0)
                    .gap(6.0)
                    .px(8.0)
                    .py(6.0)
                    .role("toolbar")
                    .label(group.label)
                    .focus_group()
                    .child(row().min_w(0.0).flex_wrap().gap(4.0).children(items))
                    .child(
                        text(group.label)
                            .font(FluentTheme::CAPTION)
                            .color(theme.secondary_text())
                            .a11y_hidden(),
                    )
            });
            item.panel(row().w_full().flex_wrap().gap(8.0).children(groups))
        });
        let (tabs, panel) = TabBar::new(self.key.clone(), self.label, selected)
            .tabs(tabs)
            .build_parts(theme, change);
        col()
            .key(self.key)
            .w_full()
            .gap(6.0)
            .child(tabs)
            .children(panel)
    }
}
