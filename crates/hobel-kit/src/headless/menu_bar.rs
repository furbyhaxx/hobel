//! A row of top-level menus sharing Kit popup placement and submenu behavior.

use std::rc::Rc;

use hobel::machine::Effects;
use hobel::{Cx, El, HasPopup, Key, KeyEvent, Tx, el, row};

use super::{Button, RovingFocus, RovingOutcome};
use crate::{CommandSet, Kit, Menu, MenuEntry, MenuItem};

/// Entries refer to shared command IDs or nest related entries under a submenu.
pub enum CommandMenuItem<'a> {
    Command(&'a str),
    Separator,
    Submenu { id: &'a str, label: &'a str, items: Vec<Self> },
}

/// One item in the top-level menu bar.
pub struct MenuGroup<'a> {
    id: &'a str,
    label: &'a str,
    items: Vec<CommandMenuItem<'a>>,
    disabled: bool,
}

impl<'a> MenuGroup<'a> {
    pub fn new(id: &'a str, label: &'a str, items: impl IntoIterator<Item = CommandMenuItem<'a>>) -> Self {
        Self { id, label, items: items.into_iter().collect(), disabled: false }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// State passed to the header renderer.
pub struct MenuHeader<'a> {
    pub label: &'a str,
    pub open: bool,
    pub disabled: bool,
}

/// The current top-level menu and its open submenu path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum MenuBarState {
    #[default]
    Closed,
    Open {
        id: String,
        submenus: Vec<String>,
    },
}

enum Event {
    Open(String),
    Close,
    Submenu(String, bool),
}

enum Effect {
    Enter(String),
    Return(String),
}

impl MenuBarState {
    pub fn opened(&self) -> Option<&str> {
        match self {
            Self::Open { id, .. } => Some(id),
            Self::Closed => None,
        }
    }

    pub fn close(&mut self) {
        *self = Self::Closed;
    }

    fn sub_is_open(&self, path: &str) -> bool {
        matches!(self, Self::Open { submenus, .. } if submenus.iter().any(|p| p == path))
    }

    fn step(&mut self, event: Event) -> Effects<Effect> {
        match event {
            Event::Open(id) if self.opened() != Some(id.as_str()) => {
                *self = Self::Open { id: id.clone(), submenus: Vec::new() };
                Effects::one(Effect::Enter(id))
            }
            Event::Close => match std::mem::take(self) {
                Self::Open { id, .. } => Effects::one(Effect::Return(id)),
                Self::Closed => Effects::none(),
            },
            Event::Submenu(key, open) => {
                if let Self::Open { submenus, .. } = self {
                    if open && !submenus.contains(&key) {
                        submenus.push(key);
                    } else if !open {
                        submenus
                            .retain(|p| p != &key && !p.strip_prefix(&key).is_some_and(|tail| tail.starts_with('/')));
                    }
                }
                Effects::none()
            }
            Event::Open(_) => Effects::none(),
        }
    }
}

type Lens<S> = dyn for<'s> Fn(&'s mut S) -> &'s mut MenuBarState;

struct Navigation<S> {
    prefix: String,
    groups: Vec<(String, bool)>,
    state: Rc<Lens<S>>,
}

impl<S> Navigation<S> {
    fn header_key(&self, id: &str) -> String {
        format!("{}-header-{id}", self.prefix)
    }

    fn popup_key(&self, id: &str) -> String {
        format!("{}-popup-{id}", self.prefix)
    }

    fn dispatch(&self, state: &mut S, tx: &mut Tx, event: Event, restore: bool) {
        for effect in (self.state)(state).step(event) {
            match effect {
                Effect::Enter(id) => tx.focus(format!("{}-menu", self.popup_key(&id)), tx.by_keys()),
                Effect::Return(id) if restore => tx.return_focus(self.header_key(&id), tx.by_keys()),
                Effect::Return(_) => {}
            }
        }
    }

    fn keys(&self, state: &mut S, event: &KeyEvent, tx: &mut Tx) -> bool {
        if event.mods.cmd || event.mods.ctrl || event.mods.alt || event.mods.logo {
            return false;
        }
        if event.key == Key::Tab {
            self.dispatch(state, tx, Event::Close, false);
            return false;
        }
        if event.mods.shift || !matches!(event.key, Key::Left | Key::Right) {
            return false;
        }
        let active = (self.state)(state).opened().and_then(|id| self.groups.iter().position(|(group, _)| group == id));
        let outcome = RovingFocus::horizontal().active(active).handle_key(
            event,
            tx.key_direction(),
            tx.clock(),
            self.groups.len(),
            |i| self.groups[i].0.as_str(),
            |i| self.groups[i].1,
        );
        if let RovingOutcome::Moved(next) = outcome {
            self.dispatch(state, tx, Event::Open(self.groups[next].0.clone()), true);
            return true;
        }
        false
    }
}

/// A reusable menu bar with app-owned state and caller-painted headers.
pub struct MenuBar<'a, S> {
    key: String,
    label: String,
    commands: &'a CommandSet<S>,
    groups: Vec<MenuGroup<'a>>,
}

impl<'a, S: 'static> MenuBar<'a, S> {
    pub fn new(key: impl Into<String>, label: impl Into<String>, commands: &'a CommandSet<S>) -> Self {
        Self { key: key.into(), label: label.into(), commands, groups: Vec::new() }
    }

    pub fn group(mut self, group: MenuGroup<'a>) -> Self {
        self.groups.push(group);
        self
    }

    pub fn build(
        self,
        app: &S,
        cx: &Cx<S>,
        kit: &Kit,
        layer: &mut Vec<El>,
        state: (&MenuBarState, impl for<'s> Fn(&'s mut S) -> &'s mut MenuBarState + 'static),
        render: impl Fn(MenuHeader<'_>) -> El,
    ) -> El {
        let (model, lens) = state;
        let nav = Rc::new(Navigation {
            prefix: self.key.clone(),
            groups: self.groups.iter().map(|g| (g.id.to_owned(), g.disabled)).collect(),
            state: Rc::new(lens),
        });
        let open = model.opened();
        let mut bar =
            row().key(self.key.clone()).role("menubar").label(self.label).focus_group().w_full().gap(2.0).flex_wrap();
        for group in self.groups {
            let shown = open == Some(group.id) && !group.disabled;
            let key = nav.header_key(group.id);
            let menu = Menu::new(nav.popup_key(group.id)).label(group.label).open(shown).gutter(4.0).padding(4.0);
            let id = group.id.to_owned();
            let mut visual = render(MenuHeader { label: group.label, open: shown, disabled: group.disabled })
                .key(key.clone())
                .focus_selected(shown);
            if !group.disabled {
                let (hover, target) = (Rc::clone(&nav), id.clone());
                visual = visual.on_hover_change(move |s: &mut S, inside, tx| {
                    if inside && (hover.state)(s).opened().is_some() {
                        hover.dispatch(s, tx, Event::Open(target.clone()), true);
                    }
                });
                let (keys, target) = (Rc::clone(&nav), id.clone());
                visual = visual.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                    if ev.mods == hobel::Mods::default() && matches!(ev.key, Key::Down | Key::Up) {
                        keys.dispatch(s, tx, Event::Open(target.clone()), true);
                        true
                    } else {
                        false
                    }
                });
            }
            let mut header = Button::new(visual)
                .label(group.label)
                .disabled(group.disabled)
                .expanded(shown)
                .has_popup(HasPopup::Menu);
            if shown {
                header = header.controls(menu.surface_key());
                let close_nav = Rc::clone(&nav);
                let close = move |s: &mut S, tx: &mut Tx| close_nav.dispatch(s, tx, Event::Close, true);
                let scrim = bar_scrim(cx, &self.key, close.clone());
                let on_key = Rc::clone(&nav);
                let mut menu = menu.light_dismiss(scrim, close).on_surface_key(move |s, e, tx| on_key.keys(s, e, tx));
                for entry in entries(group.items, &menu.surface_key(), self.commands, app, model, &nav) {
                    menu = match entry {
                        MenuEntry::Item(item) => menu.item(*item),
                        MenuEntry::Separator => menu.separator(),
                        MenuEntry::Label(label) => menu.group_label(label),
                    };
                }
                menu.mount_at(&key, kit, layer);
            }
            let press = Rc::clone(&nav);
            bar = bar.child(
                header
                    .on_press_tx(move |s: &mut S, tx| {
                        let event = if (press.state)(s).opened() == Some(id.as_str()) {
                            Event::Close
                        } else {
                            Event::Open(id.clone())
                        };
                        press.dispatch(s, tx, event, true);
                    })
                    .build()
                    .role("menuitem"),
            );
        }
        bar
    }
}

fn entries<S: 'static>(
    items: Vec<CommandMenuItem<'_>>,
    prefix: &str,
    commands: &CommandSet<S>,
    app: &S,
    model: &MenuBarState,
    nav: &Rc<Navigation<S>>,
) -> Vec<MenuEntry> {
    items
        .into_iter()
        .filter_map(|item| match item {
            CommandMenuItem::Command(id) => {
                let nav = Rc::clone(nav);
                Some(MenuEntry::item(commands.get(id)?.menu_item(
                    app,
                    format!("{prefix}-{id}").replace('/', "-"),
                    move |s, tx| nav.dispatch(s, tx, Event::Close, true),
                )))
            }
            CommandMenuItem::Separator => Some(MenuEntry::Separator),
            CommandMenuItem::Submenu { id, label, items } => {
                let path = format!("{prefix}/{id}");
                let submenu = entries(items, &path, commands, app, model, nav);
                let open = model.sub_is_open(&path);
                let nav = Rc::clone(nav);
                let item = MenuItem::new(label).key(path.replace('/', "-")).submenu(submenu, open).on_submenu(
                    move |s, open| {
                        (nav.state)(s).step(Event::Submenu(path.clone(), open));
                    },
                );
                Some(MenuEntry::item(item))
            }
        })
        .collect()
}

fn bar_scrim<S: 'static>(cx: &Cx<S>, key: &str, close: impl Fn(&mut S, &mut Tx) + Clone + 'static) -> El {
    let (width, height) = cx.window_size();
    let [x, y, w, h] = cx.window_layout(key).unwrap_or_default();
    let left = x.clamp(0.0, width);
    let top = y.clamp(0.0, height);
    let right = (x + w).clamp(left, width);
    let bottom = (y + h).clamp(top, height);
    let rects = [
        (0.0, 0.0, width, top),
        (0.0, bottom, width, height - bottom),
        (0.0, top, left, bottom - top),
        (right, top, width - right, bottom - top),
    ];
    let targets = rects.into_iter().enumerate().filter_map(|(i, (x, y, w, h))| {
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let primary = close.clone();
        let secondary = close.clone();
        Some(
            el().key(format!("{key}-outside-{i}"))
                .absolute(x, y)
                .size(w, h)
                .unmirrored()
                .on_press_tx(primary)
                .on_secondary_press(move |s, _, tx| secondary(s, tx))
                .role("none"),
        )
    });
    el().key(format!("{key}-outside")).absolute(0.0, 0.0).size(width, height).unmirrored().children(targets)
}
