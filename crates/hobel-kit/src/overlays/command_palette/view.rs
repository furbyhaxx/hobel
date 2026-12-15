//! Modal presentation, virtual result rows, and command dispatch.

use std::{
    collections::{BTreeSet, HashSet},
    rc::Rc,
};

use hobel::{El, GrowthSpec, Key, KeyEvent, Mods, Tx, col, el, icon, row, text};

use crate::{Button, ButtonVariant, Command, CommandSet, Keybind, Kit, TextInput, search::Fold};

use super::{CommandPaletteEffect, CommandPaletteEvent, CommandPalettePhase, CommandPaletteState};
use crate::overlays::combobox::{ComboboxOption, rank_suggestions};

type Access<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut CommandPaletteState>;

/// Palette metadata for a command ID registered in a [CommandSet].
#[derive(Clone, Debug)]
pub struct CommandPaletteItem {
    id: String,
    category: Option<String>,
    disabled_reason: Option<String>,
}

impl CommandPaletteItem {
    /// Includes the registered command with this ID.
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into(), category: None, disabled_reason: None }
    }

    /// Groups the command under a category chip. Blank labels are ignored.
    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.category = crate::nonblank(category);
        self
    }

    /// Subtitle to show when the command's live state disables it.
    pub fn disabled_reason(mut self, reason: impl Into<String>) -> Self {
        self.disabled_reason = crate::nonblank(reason);
        self
    }
}

struct Catalogue<S> {
    items: Vec<CommandPaletteItem>,
    commands: Vec<Rc<Command<S>>>,
    search: Vec<ComboboxOption>,
    categories: BTreeSet<String>,
}

impl<S: 'static> Catalogue<S> {
    fn rank(&self, query: &str, category: Option<&str>, fold: Fold) -> Vec<usize> {
        let in_category = |i: &usize| category.is_none_or(|c| self.items[*i].category.as_deref() == Some(c));
        let mut ranked = rank_suggestions(&self.search, query);
        if !query.trim().is_empty() && ranked.len() < self.items.len() {
            let matched: HashSet<_> = ranked.iter().copied().collect();
            ranked.extend(self.search.iter().enumerate().filter_map(|(i, option)| {
                (in_category(&i)
                    && !matched.contains(&i)
                    && (fold.contains(&option.label, query) || fold.contains(&option.detail, query)))
                .then_some(i)
            }));
        }
        ranked.retain(in_category);
        ranked
    }
}

/// A keyboard-searchable command picker with a modal focus trap.
///
/// Keep the catalogue on the app and open its [CommandPaletteState] from any trigger.
/// Mount with [Self::build] and [crate::root].
pub struct CommandPalette<S> {
    key: String,
    label: String,
    fold: Fold,
    catalogue: Rc<Catalogue<S>>,
    access: Access<S>,
}

impl<S: 'static> CommandPalette<S> {
    /// Configures the palette with a window-unique key and a state accessor.
    /// Entries with unknown IDs are omitted; the first entry for each ID wins.
    pub fn new(
        key: impl Into<String>,
        commands: &CommandSet<S>,
        items: impl IntoIterator<Item = CommandPaletteItem>,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut CommandPaletteState + 'static,
    ) -> Self {
        let mut catalogue =
            Catalogue { items: Vec::new(), commands: Vec::new(), search: Vec::new(), categories: BTreeSet::new() };
        let mut seen = HashSet::new();
        for item in items {
            if let Some(command) = commands.get(&item.id)
                && seen.insert(item.id.clone())
            {
                if let Some(category) = &item.category {
                    catalogue.categories.insert(category.clone());
                }
                let mut option = ComboboxOption::new(&item.id, command.label());
                if let Some(category) = &item.category {
                    option.detail.clone_from(category);
                }
                catalogue.search.push(option);
                catalogue.commands.push(command.clone());
                catalogue.items.push(item);
            }
        }
        Self {
            key: key.into(),
            label: "Command palette".into(),
            fold: Fold::default(),
            catalogue: Rc::new(catalogue),
            access: Rc::new(access),
        }
    }

    /// Sets the accessible name of the dialog and its visible heading.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Sets the query's language for Unicode matching.
    pub fn language(mut self, language: &str) -> Self {
        self.fold = Fold::for_language(language);
        self
    }

    /// Mounts the modal only while open. Pass the same state that the accessor reaches.
    pub fn build(&self, s: &S, state: &CommandPaletteState, k: &Kit, layer: &mut Vec<El>) {
        let CommandPalettePhase::Open { return_focus, active_category, selected } = state.phase() else {
            return;
        };
        let category = active_category.as_deref();
        let ranked: Rc<[_]> = self.catalogue.rank(&state.query.text, category, self.fold).into();
        let active = enabled_choice(&self.catalogue, s, &ranked, *selected);
        let input = self.input(state, active, k);
        let metrics = k.dialog_metrics();
        let title = text(&self.label).font(metrics.title.unwrap_or(k.ty.ui_medium)).color(k.c.text_base).truncate();
        let mut header = col().w_full().padding(metrics.padding).gap(metrics.padding / 2.0).child(title).child(input);
        if !self.catalogue.categories.is_empty() {
            let mut chips = row().w_full().gap(metrics.padding / 2.0).scroll_x().label("Command categories");
            chips = chips.child(self.chip(None, category, k));
            for value in &self.catalogue.categories {
                chips = chips.child(self.chip(Some(value), category, k));
            }
            header = header.child(chips);
        }
        let access = self.access.clone();
        let mut panel = col()
            .key(format!("{}-dialog", self.key))
            .role("dialog")
            .label(&self.label)
            .w_full()
            .max_w(560.0)
            .shrink()
            .min_h(0.0)
            .radius(metrics.radius)
            .fill(k.c.layer_01)
            .child(header)
            .child(self.results(ranked, active, k))
            .modal_tx(true, move |s: &mut S, tx| close(access(s), tx));
        if let Some(key) = return_focus {
            panel = panel.focus_return(key);
        }
        layer.push(
            el().key(format!("{}-scrim", self.key)).absolute(0.0, 0.0).w_full().h_full().fill(k.c.scrim).a11y_hidden(),
        );
        layer.push(
            col()
                .key(format!("{}-layer", self.key))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .window_inset_padding([metrics.padding; 4])
                .center()
                .child(k.elevate(panel, &k.elevation.overlay)),
        );
    }

    fn option_key(&self, i: usize) -> String {
        format!("{}-option-{}", self.key, self.catalogue.items[i].id)
    }

    fn input(&self, state: &CommandPaletteState, active: Option<usize>, k: &Kit) -> El {
        let (edit, change, access) = (self.access.clone(), self.access.clone(), self.access.clone());
        let (catalogue, prefix, fold) = (self.catalogue.clone(), format!("{}-option-", self.key), self.fold);
        TextInput::new(&state.query)
            .width(None)
            .leading_icon(k.glyph.search)
            .placeholder(hobel::labels::label(hobel::Label::Search(None)))
            .label(hobel::labels::label(hobel::Label::Search(Some(&self.label))))
            .auto_complete(hobel::AutoComplete::List)
            .active_descendant(active.map(|i| self.option_key(i)))
            .on_edit(move |s: &mut S| &mut edit(s).query)
            .on_change(move |s: &mut S, _| {
                change(s).step(CommandPaletteEvent::Edited);
            })
            .on_key(move |s: &mut S, ev, tx| search_key(s, ev, tx, &access, &catalogue, &prefix, fold))
            .build(k)
            .key(format!("{}-search", self.key))
            .autofocus()
    }

    fn chip(&self, category: Option<&str>, active: Option<&str>, k: &Kit) -> El {
        let selected = category == active;
        let label = category.unwrap_or("All");
        let key = category.map_or_else(|| format!("{}-all", self.key), |name| format!("{}-category-{name}", self.key));
        let category = category.map(str::to_owned);
        let access = self.access.clone();
        Button::new(label)
            .variant(if selected { ButtonVariant::Contrast } else { ButtonVariant::Outline })
            .on_press(move |s: &mut S| {
                access(s).step(CommandPaletteEvent::Category(category.as_deref()));
            })
            .build(k)
            .key(key)
            .role("togglebutton")
            .checked(selected)
    }

    fn results(&self, ranked: Rc<[usize]>, active: Option<usize>, k: &Kit) -> El {
        let metrics = k.dialog_metrics();
        let empty = ranked.is_empty();
        let rows = if empty {
            col().padding(metrics.padding).child(text("No commands found").font(k.ty.ui).color(k.c.text_muted))
        } else {
            let keys = ranked.clone();
            let key_catalogue = self.catalogue.clone();
            let prefix = format!("{}-option-", self.key);
            let catalogue = self.catalogue.clone();
            let access = self.access.clone();
            let k = k.clone();
            let count = ranked.len();
            let row_h = k.popup_row_metrics().height.max(k.ty.ui.size + k.ty.ui_compact.size + metrics.padding);
            let selected = active.map(|i| self.option_key(i));
            let virtual_rows = col()
                .key("rows")
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows(
                    count,
                    row_h,
                    move |_: &S, at| format!("{prefix}{}", key_catalogue.items[keys[at]].id).into(),
                    move |s: &S, at| {
                        let index = ranked[at];
                        let command = &catalogue.commands[index];
                        let disabled = !command.status(s).enabled;
                        let item = &catalogue.items[index];
                        let reason = item.disabled_reason.as_deref().filter(|_| disabled);
                        let mut title = col()
                            .min_w(0.0)
                            .grow(1.0)
                            .shrink()
                            .child(text(command.label()).font(k.ty.ui).color(k.c.text_base).truncate());
                        if let Some(reason) = reason {
                            title = title.child(text(reason).font(k.ty.ui_compact).color(k.c.text_muted).truncate());
                        }
                        let selected = active == Some(index);
                        let mut option = row()
                            .role("option")
                            .label(command.label())
                            .disabled(disabled)
                            .position_in_set(at + 1, count)
                            .focus_selected(selected)
                            .focusable(false)
                            .w_full()
                            .h(row_h)
                            .px(metrics.padding / 2.0)
                            .gap(metrics.padding / 2.0)
                            .radius(k.popup_row_metrics().radius)
                            .center_y();
                        if selected {
                            option = option.fill(k.c.hover);
                        }
                        if let Some(glyph) = command.glyph() {
                            option = option.child(icon(glyph, k.ty.ui_compact.size).color(k.c.icon_base).a11y_hidden());
                        }
                        option = option.child(title.a11y_hidden());
                        if let Some(chord) = command.chord() {
                            let shortcut = chord.label();
                            option = option.child(Keybind::new(&[&shortcut]).build(&k).a11y_hidden()).description(
                                match reason {
                                    Some(r) => format!("{r}. {shortcut}"),
                                    None => shortcut,
                                },
                            );
                        } else if let Some(reason) = reason {
                            option = option.description(reason);
                        }
                        if disabled {
                            k.disabled_dim(option, true)
                        } else {
                            let command = command.clone();
                            let access = access.clone();
                            option.on_press_tx(move |s: &mut S, tx| activate(&command, &access, s, tx))
                        }
                    },
                )
                .virtual_selected_row(selected.as_deref())
                .reveal_selected(true);
            col()
                .key("viewport")
                .role("listbox")
                .label("Commands")
                .w_full()
                .h(row_h * count.min(8) as f32)
                .min_h(0.0)
                .shrink()
                .scroll(hobel::ScrollSpec::default())
                .clip_soft(0.0)
                .child(virtual_rows)
        };
        col()
            .w_full()
            .shrink()
            .min_h(0.0)
            .preserve_focus_on_press(true)
            .child(el().w_full().h(1.0).fill(k.c.border_muted).a11y_hidden())
            .child(rows)
    }
}

fn enabled_choice<S: 'static>(catalogue: &Catalogue<S>, state: &S, ranked: &[usize], selected: usize) -> Option<usize> {
    let mut choices = ranked.iter().copied().filter(|&i| catalogue.commands[i].status(state).enabled);
    let mut choice = choices.next()?;
    for next in choices.take(selected) {
        choice = next;
    }
    Some(choice)
}

fn close(state: &mut CommandPaletteState, tx: &mut Tx) {
    for CommandPaletteEffect::RestoreFocus(key) in state.close() {
        tx.focus(key, tx.focus_visible());
    }
}

fn activate<S: 'static>(command: &Command<S>, access: &Access<S>, s: &mut S, tx: &mut Tx) {
    if matches!(access(s).phase(), CommandPalettePhase::Open { .. }) && command.invoke(s, tx) {
        close(access(s), tx);
    }
}

fn search_key<S: 'static>(
    s: &mut S,
    event: &KeyEvent,
    tx: &mut Tx,
    access: &Access<S>,
    catalogue: &Catalogue<S>,
    prefix: &str,
    fold: Fold,
) -> bool {
    let state = access(s);
    if event.mods != Mods::default() || state.query.preedit().is_some() {
        return false;
    }
    let CommandPalettePhase::Open { active_category, selected, .. } = state.phase() else {
        return false;
    };
    let selected = *selected;
    match event.key {
        Key::Up | Key::Down | Key::Enter if !tx.key_repeat() || event.key != Key::Enter => {
            let ranked = catalogue.rank(&state.query.text, active_category.as_deref(), fold);
            if event.key == Key::Enter {
                if let Some(i) = enabled_choice(catalogue, s, &ranked, selected) {
                    activate(&catalogue.commands[i], access, s, tx);
                }
            } else {
                let enabled = ranked.iter().copied().filter(|&i| catalogue.commands[i].status(s).enabled).count();
                let state = access(s);
                state.step(if event.key == Key::Up {
                    CommandPaletteEvent::Previous(enabled)
                } else {
                    CommandPaletteEvent::Next(enabled)
                });
                if let CommandPalettePhase::Open { selected, .. } = state.phase() {
                    let selected = *selected;
                    if let Some(i) = enabled_choice(catalogue, s, &ranked, selected) {
                        tx.scroll_into_view(format!("{prefix}{}", catalogue.items[i].id));
                    }
                }
            }
            true
        }
        Key::Enter => true,
        _ => false,
    }
}
