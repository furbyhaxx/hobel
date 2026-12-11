//! A note preview whose menus, ribbon and toolbar share actual notebook commands.

use hobel::{Chord, ChordKey, ChordMod, Cx, El, KeyEvent, Tx, col};
use hobel_fluent::{
    Button, Command, CommandBar, CommandMenuItem, CommandSet, CommandState, CompoundButton,
    FluentTheme, MenuBar, MenuBarState, MenuButton, MenuGroup, Ribbon, RibbonGroup, RibbonTab,
    SplitButton, Toolbar,
};
use hobel_icons as glyphs;

use super::{Page, State, card, scratchpad};
use crate::state::Note;

const PRIMARY: &[&str] = &[
    "new-note",
    "notebook",
    "archive",
    "preferences",
    "details",
    "sort-title",
    "include-archived",
    "open-selection",
];

pub(super) struct Showcase {
    registry: CommandSet<State>,
    menu: MenuBarState,
    bar_open: bool,
    tools_open: bool,
    locations_open: bool,
    creation_open: bool,
    tab: usize,
    show_details: bool,
    selected: Option<usize>,
    pub(super) promote: bool,
}

impl Default for Showcase {
    fn default() -> Self {
        Self {
            registry: registry(),
            menu: MenuBarState::Closed,
            bar_open: false,
            tools_open: false,
            locations_open: false,
            creation_open: false,
            tab: 0,
            show_details: false,
            selected: None,
            promote: false,
        }
    }
}

impl Showcase {
    pub(super) fn dismiss(&mut self) {
        self.menu.close();
        self.bar_open = false;
        self.tools_open = false;
        self.locations_open = false;
        self.creation_open = false;
    }
}

fn registry() -> CommandSet<State> {
    CommandSet::new([
        Command::new("new-note", "New note", |s: &mut State, tx| {
            s.add_note();
            tx.focus("note-title", true);
        })
        .icon(&glyphs::PLUS),
        Command::new("notebook", "Open notebook", |s: &mut State, tx| {
            s.go(Page::Notebook, tx)
        })
        .icon(&glyphs::NOTEBOOK),
        Command::new("archive", "Open archive", |s: &mut State, tx| {
            s.go(Page::Archive, tx)
        })
        .icon(&glyphs::ARCHIVE),
        Command::new("preferences", "Preferences", |s: &mut State, tx| {
            s.go(Page::Preferences, tx)
        })
        .icon(&glyphs::SETTINGS),
        Command::new("details", "Show note details", |s: &mut State, _| {
            s.catalog.commands.show_details = !s.catalog.commands.show_details;
        })
        .icon(&glyphs::PANEL_RIGHT)
        .state(|s| CommandState::toggle(s.catalog.commands.show_details)),
        Command::new("sort-title", "Sort by title", |s: &mut State, _| {
            s.catalog.sort_by_title = !s.catalog.sort_by_title;
        })
        .icon(&glyphs::SORT_ASC)
        .state(|s| CommandState::toggle(s.catalog.sort_by_title)),
        Command::new(
            "include-archived",
            "Include archived",
            |s: &mut State, _| {
                s.catalog.include_archived = !s.catalog.include_archived;
                if selected_note(s).is_none() {
                    s.catalog.commands.selected = None;
                }
            },
        )
        .icon(&glyphs::EYE)
        .shortcut(
            Chord::new(ChordKey::Char('h'))
                .with(ChordMod::Primary)
                .with(ChordMod::Shift),
        )
        .state(|s| CommandState::toggle(s.catalog.include_archived)),
        Command::new("open-selection", "Open selection", |s: &mut State, tx| {
            if let Some(id) = selected_note(s) {
                s.go(Page::Note(id), tx);
            }
        })
        .icon(&glyphs::EDIT_3)
        .state(|s| CommandState::action().disabled(selected_note(s).is_none())),
        Command::new("scratchpad", "Open scratchpad", |_: &mut State, _| {
            scratchpad::open()
        })
        .icon(&glyphs::NOTEBOOK_PEN),
    ])
}

fn included(note: &Note, s: &State) -> bool {
    !note.archived || s.catalog.include_archived
}

fn selected_note(s: &State) -> Option<usize> {
    let id = s.catalog.commands.selected?;
    s.notes.get(id).filter(|note| included(note, s)).map(|_| id)
}

pub(super) fn shortcut(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let commands = s.catalog.commands.registry.clone();
    let header = s
        .catalog
        .commands
        .menu
        .opened()
        .map(|id| format!("notebook-menu-header-{id}"));
    let handled = commands.handle_shortcut(s, event, tx);
    if handled && !tx.key_repeat() {
        s.catalog.commands.dismiss();
        if let Some(header) = header {
            tx.return_focus(header, true);
        }
    }
    handled
}

pub(super) fn view(s: &State, cx: &Cx<State>, theme: &FluentTheme, layer: &mut Vec<El>) -> El {
    use CommandMenuItem::{Command as Item, Separator, Submenu};

    let demo = &s.catalog.commands;
    let commands = &demo.registry;
    let menus = MenuBar::new("notebook-menu", "Notebook menus", commands)
        .group(MenuGroup::new(
            "notebook",
            "Notebook",
            [
                Item("new-note"),
                Item("open-selection"),
                Separator,
                Submenu {
                    id: "locations",
                    label: "Locations",
                    items: vec![Item("notebook"), Item("archive")],
                },
            ],
        ))
        .group(MenuGroup::new(
            "view",
            "View",
            [
                Item("details"),
                Submenu {
                    id: "filter",
                    label: "Note visibility",
                    items: vec![Item("include-archived")],
                },
                Item("sort-title"),
            ],
        ))
        .group(MenuGroup::new(
            "tools",
            "Tools",
            [Item("scratchpad"), Item("preferences")],
        ))
        .build(s, cx, theme, layer, &demo.menu, |s: &mut State| {
            &mut s.catalog.commands.menu
        });
    let bar = CommandBar::new("notebook-bar", "Notebook commands", commands)
        .primary(PRIMARY)
        .pinned(&["new-note"])
        .priorities(&[("open-selection", 1)])
        .secondary(&["scratchpad"])
        .open(demo.bar_open)
        .build(s, cx, theme, layer, |s, open, _| {
            s.catalog.commands.bar_open = open
        });
    let ribbon = Ribbon::new("notebook-ribbon", "Notebook ribbon", commands, demo.tab)
        .tab(
            RibbonTab::new("notebook", "Notebook")
                .group(RibbonGroup::new("Notes", &["new-note", "open-selection"]))
                .group(RibbonGroup::new(
                    "Preview",
                    &["include-archived", "sort-title"],
                )),
        )
        .tab(
            RibbonTab::new("view", "View")
                .group(RibbonGroup::new("Layout", &["details", "sort-title"]))
                .group(RibbonGroup::new("Locations", &["archive", "preferences"])),
        )
        .build(s, theme, |s, index, _, _| s.catalog.commands.tab = index);
    let tools = Toolbar::new("preview-tools", "Note preview toolbar", commands)
        .items(&["details", "sort-title", "include-archived"])
        .pinned(&["details"])
        .open(demo.tools_open)
        .build(s, cx, theme, layer, |s, open, _| {
            s.catalog.commands.tools_open = open
        });
    let archive_action = commands.get("archive").cloned().map(|command| {
        CompoundButton::new(
            Button::new("preview-open-archive", command.label()).icon(&glyphs::ARCHIVE),
            "Browse notes you've set aside.",
        )
        .build(theme, move |s, tx| {
            command.invoke(s, tx);
        })
    });
    let locations = MenuButton::new(
        "preview-locations",
        "Locations",
        commands,
        &["notebook", "archive", "preferences"],
    )
    .open(demo.locations_open)
    .build(s, cx, theme, layer, |s, open, _| {
        s.catalog.commands.locations_open = open;
    });
    let creation = commands.get("new-note").cloned().map(|command| {
        SplitButton::new(
            Button::new("preview-new-note", command.label()).icon(&glyphs::PLUS),
            MenuButton::new(
                "preview-creation",
                "More ways to start",
                commands,
                &["scratchpad"],
            )
            .open(demo.creation_open),
        )
        .build(
            s,
            cx,
            theme,
            layer,
            move |s, tx| {
                command.invoke(s, tx);
            },
            |s, open, _| s.catalog.commands.creation_open = open,
        )
    });
    col()
        .w_full()
        .gap(8.0)
        .child(
            card("Notebook commands", theme)
                .child(menus)
                .child(bar)
                .child(ribbon),
        )
        .child(
            card("Note preview", theme)
                .children(archive_action)
                .child(locations)
                .children(creation)
                .child(tools)
                .child(preview(s, theme, &theme.kit(cx.system_dark()))),
        )
}

fn preview(s: &State, theme: &FluentTheme, kit: &hobel_kit::Kit) -> El {
    let selected = selected_note(s);
    let mut notes: Vec<_> = s
        .notes
        .iter()
        .enumerate()
        .filter(|(_, note)| included(note, s))
        .collect();
    if s.catalog.sort_by_title {
        notes.sort_by_key(|(_, note)| note.name());
    }
    let mut list = hobel_kit::List::new()
        .active(None)
        .empty_message("No notes");
    for (id, note) in notes {
        let mut content = hobel_fluent::ListRow::new(note.name()).icon(&glyphs::FILE_TEXT);
        if s.catalog.commands.show_details {
            let count = note.body.text.split_whitespace().count();
            let detail = if note.archived {
                format!("Archived · {count} words")
            } else {
                format!("{count} words")
            };
            content = content.detail(detail);
        }
        list = list.item(
            hobel_kit::ListItem::new(note.name())
                .key(format!("preview-note-{id}"))
                .selected(selected == Some(id))
                .content(content.build(theme))
                .on_select(move |s: &mut State, _| s.catalog.commands.selected = Some(id)),
        );
    }
    list.build(kit)
}
