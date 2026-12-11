//! Command bars and toolbars with a shared overflow menu.

use std::rc::Rc;

use hobel::{Anim, Cursor, Cx, El, Tx, icon, row, text};
use hobel_kit::{Command, CommandSet, Menu, OverflowGroup, fit_overflow, headless};

use crate::{FluentTheme, FluentTransition, Tooltip};

const BUTTON_HEIGHT: f32 = 34.0;
const GAP: f32 = 4.0;

/// Primary commands on one line, with secondary commands and excess primary commands in More.
pub struct CommandBar<'a, S> {
    key: String,
    label: String,
    commands: &'a CommandSet<S>,
    primary: &'a [&'a str],
    secondary: &'a [&'a str],
    priorities: &'a [(&'a str, i32)],
    pinned: &'a [&'a str],
    open: bool,
}

impl<'a, S: 'static> CommandBar<'a, S> {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        commands: &'a CommandSet<S>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            commands,
            primary: &[],
            secondary: &[],
            priorities: &[],
            pinned: &[],
            open: false,
        }
    }

    pub fn primary(mut self, ids: &'a [&'a str]) -> Self {
        self.primary = ids;
        self
    }

    pub fn secondary(mut self, ids: &'a [&'a str]) -> Self {
        self.secondary = ids;
        self
    }

    /// Prefer higher-priority commands when there is insufficient room for every command.
    pub fn priorities(mut self, priorities: &'a [(&'a str, i32)]) -> Self {
        self.priorities = priorities;
        self
    }

    /// Reserve space for these primary commands before fitting other commands.
    pub fn pinned(mut self, ids: &'a [&'a str]) -> Self {
        self.pinned = ids;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Fits commands to the laid-out container, measured in points. Attach the layer to
    /// the window overlay root. The passed callback owns the overflow's open state.
    pub fn build(
        self,
        state: &S,
        cx: &Cx<S>,
        theme: &FluentTheme,
        layer: &mut Vec<El>,
        toggle: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> El {
        let kit = theme.kit(cx.system_dark());
        let primary: Vec<_> = self
            .primary
            .iter()
            .filter_map(|id| self.commands.get(id))
            .collect();
        let secondary: Vec<_> = self
            .secondary
            .iter()
            .filter_map(|id| self.commands.get(id))
            .collect();
        let widths: Vec<_> = primary
            .iter()
            .map(|command| button_width(command, cx.system_text_scale()))
            .collect();
        let available = cx
            .layout_size(&self.key)
            .map_or(cx.window_size().0, |size| size[0]);
        let groups: Vec<_> = widths
            .iter()
            .zip(&primary)
            .map(|(&width, command)| OverflowGroup {
                width,
                priority: self
                    .priorities
                    .iter()
                    .find_map(|&(id, priority)| (id == command.id()).then_some(priority))
                    .unwrap_or(0),
                pinned: self.pinned.contains(&command.id()),
            })
            .collect();
        let has_secondary = !secondary.is_empty();
        let visible = fit_overflow(&groups, available, GAP, BUTTON_HEIGHT, has_secondary);
        let mut bar = row()
            .key(self.key.clone())
            .label(self.label)
            .role("toolbar")
            .focus_group()
            .w_full()
            .min_w(0.0)
            .gap(GAP)
            .items_center();
        for ((command, &width), _) in primary
            .iter()
            .zip(&widths)
            .zip(&visible)
            .filter(|(_, show)| **show)
        {
            bar = bar.child(command_button(
                format!("{}-{}", self.key, command.id()),
                command,
                state,
                theme,
                Some(width),
            ));
        }
        let toggle = Rc::new(toggle);
        let close = Rc::clone(&toggle);
        let keys: Vec<_> = primary
            .iter()
            .map(|command| format!("{}-{}", self.key, command.id()))
            .collect();
        let fallback = primary
            .iter()
            .position(|command| command.status(state).enabled)
            .map(|index| keys[index].clone());
        let open = self.open;
        let more_key = format!("{}-more", self.key);
        let overflow_focus = more_key.clone();
        bar = bar.on_layout_tx(move |s: &mut S, [_, _, width, _], tx| {
            let next = fit_overflow(&groups, width, GAP, BUTTON_HEIGHT, has_secondary);
            if open && !has_secondary && next.iter().all(|show| *show) {
                close(s, false, tx);
                if let Some(key) = &fallback {
                    tx.return_focus(key.clone(), tx.focus_visible());
                }
            } else if keys
                .iter()
                .zip(next)
                .any(|(key, show)| !show && tx.focused() == Some(key.as_str()))
            {
                tx.return_focus(overflow_focus.clone(), tx.focus_visible());
            } else {
                tx.live_only();
            }
        });
        if visible.iter().all(|show| *show) && !has_secondary && !open {
            return bar;
        }
        let change = Rc::clone(&toggle);
        let more = headless::Button::new(
            tile(more_key.clone(), theme, false, open)
                .w(BUTTON_HEIGHT)
                .child(
                    icon(&hobel_icons::MORE_HORIZONTAL, 16.0)
                        .color(theme.text())
                        .a11y_hidden(),
                ),
        )
        .label("More commands")
        .on_press_tx(move |s: &mut S, tx| change(s, !open, tx))
        .build();
        let return_key = more_key;
        let close = move |s: &mut S, tx: &mut Tx| {
            toggle(s, false, tx);
            tx.return_focus(return_key.clone(), tx.by_keys());
        };
        let dismiss = close.clone();
        let mut menu = Menu::new(&self.key)
            .presence(Some(theme.transition(FluentTransition::Overlay)))
            .trigger(more)
            .open(open)
            .label("More commands")
            .gutter(4.0)
            .padding(4.0)
            .on_close_tx(dismiss);
        if open {
            let hidden = primary
                .iter()
                .zip(&visible)
                .filter_map(|(command, show)| (!show).then_some(command));
            for command in hidden.chain(&secondary) {
                menu = menu.item(command.menu_item(
                    state,
                    format!("{}-overflow-{}", self.key, command.id()),
                    close.clone(),
                ));
            }
        }
        bar.child(menu.build(&kit, layer))
    }
}

/// A toolbar that adapts its task actions to the available width.
pub struct Toolbar<'a, S>(CommandBar<'a, S>);

impl<'a, S: 'static> Toolbar<'a, S> {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        commands: &'a CommandSet<S>,
    ) -> Self {
        Self(CommandBar::new(key, label, commands))
    }

    pub fn items(mut self, ids: &'a [&'a str]) -> Self {
        self.0 = self.0.primary(ids);
        self
    }

    pub fn priorities(mut self, priorities: &'a [(&'a str, i32)]) -> Self {
        self.0 = self.0.priorities(priorities);
        self
    }

    pub fn pinned(mut self, ids: &'a [&'a str]) -> Self {
        self.0 = self.0.pinned(ids);
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.0 = self.0.open(open);
        self
    }

    pub fn build(
        self,
        state: &S,
        cx: &Cx<S>,
        theme: &FluentTheme,
        layer: &mut Vec<El>,
        toggle: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> El {
        self.0.build(state, cx, theme, layer, toggle)
    }
}

fn button_width<S: 'static>(command: &Command<S>, scale: f32) -> f32 {
    if command.glyph().is_some() {
        return BUTTON_HEIGHT;
    }
    let width = hobel::text::measure(command.label(), &[], FluentTheme::BUTTON, None).0;
    (width * scale.max(1.0) + 24.0)
        .ceil()
        .clamp(BUTTON_HEIGHT, 200.0)
}

pub(crate) fn tile(key: String, theme: &FluentTheme, disabled: bool, selected: bool) -> El {
    let mut visual = row()
        .key(key)
        .h(BUTTON_HEIGHT)
        .center()
        .gap(6.0)
        .radius(4.0)
        .focus_ring(2.0, -1.0, theme.focus());
    if selected {
        visual = visual
            .fill(theme.selected())
            .outline(1.0, -1.0, theme.accent());
    }
    if !disabled {
        visual = visual
            .cursor(Cursor::Pointer)
            .hover_fill(theme.hover())
            .press_fill(theme.pressed);
        if theme.forced_colors() {
            visual = visual
                .hover_motion(Anim::INSTANT, Anim::INSTANT)
                .press_motion(Anim::INSTANT, Anim::INSTANT);
        }
    }
    visual
}

pub(crate) fn command_button<S: 'static>(
    key: String,
    command: &Rc<Command<S>>,
    state: &S,
    theme: &FluentTheme,
    compact_width: Option<f32>,
) -> El {
    let status = command.status(state);
    let selected = status.checked == Some(true);
    let ink = if !status.enabled {
        theme.disabled_text()
    } else if selected {
        theme.selected_text()
    } else {
        theme.text()
    };
    let mut visual = tile(key, theme, !status.enabled, selected);
    if let Some(glyph) = command.glyph() {
        visual = visual.child(icon(glyph, 16.0).color(ink).a11y_hidden());
    }
    if compact_width.is_none() || command.glyph().is_none() {
        visual = visual.px(10.0).child(
            text(command.label())
                .font(FluentTheme::BUTTON)
                .color(ink)
                .min_w(0.0)
                .shrink()
                .truncate()
                .a11y_hidden(),
        );
    }
    if let Some(width) = compact_width {
        visual = visual.w(width);
    }
    let mut button = headless::Button::new(visual)
        .label(command.label())
        .disabled(!status.enabled);
    let mut tip = command.label().to_owned();
    if let Some(chord) = command.chord() {
        let keys = chord.label();
        button = button.shortcut(keys.clone());
        tip = format!("{tip} ({keys})");
    }
    if let Some(checked) = status.checked {
        button = button.pressed(checked);
    }
    let command = Rc::clone(command);
    let button = button
        .on_press_tx(move |s, tx| {
            command.invoke(s, tx);
        })
        .build();
    Tooltip::new(tip).build(button)
}
