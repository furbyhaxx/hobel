//! Interactive exhibits built with the public Fluent and Hobel APIs.
use super::{Page, State, workspace};
use hobel::{Cx, El, KeyEvent, Orientation, PointerPress, TextEdit, Tx, col, row, text};
use hobel_fluent::icons::IconSet;
use hobel_fluent::{
    Button, ButtonAppearance, DrawerViewport, FluentTheme, Panel, TabBar, TabItem, Tooltip,
    TreeView, controls::*,
};
use hobel_kit::Kit;

mod choices;
mod collections;
mod command_surface;
mod editors;
mod fields;
mod icons;
mod identity;
mod loading;
mod media;
mod notifications;
mod overlays;
mod rating;
mod scratchpad;
mod surfaces;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Exhibit {
    #[default]
    Basics,
    Inputs,
    Library,
    Editors,
    Fields,
    Commands,
    Icons,
    Notifications,
    Media,
}

#[derive(Clone, Copy, Default)]
enum BasicsScene {
    #[default]
    Widgets,
    Surfaces,
    Identity,
}

#[derive(Default)]
enum Surface {
    #[default]
    Closed,
    Menu(PointerPress),
    Dialog,
}

pub(super) struct Catalog {
    pub(super) exhibit: Exhibit,
    basics: BasicsScene,
    choices: choices::Choices,
    collections: collections::Collections,
    commands: command_surface::Showcase,
    editors: editors::Editors,
    fields: fields::Fields,
    tree: TreeModel<FileNode<()>>,
    picked: String,
    identity: identity::Showcase,
    jump: ComboboxState,
    loading: loading::Showcase,
    media: media::Showcase,
    notifications: notifications::Showcase,
    progress_format_open: bool,
    rating: rating::Showcase,
    surfaces: surfaces::Showcase,
    percent: bool,
    date: DateFieldState,
    surface: Surface,
    overlays: overlays::Overlays,
    filter: TextEdit,
    face: IconSet,
    offset: usize,
    progress: f32,
    include_archived: bool,
    sort_by_title: bool,
}

impl Default for Catalog {
    fn default() -> Self {
        let mut tree = FileTree::new().compact_folders(false).build([
            ("Field guide/Habitats/Riverbank", ()),
            ("Field guide/Habitats/Woodland", ()),
            ("Field guide/Equipment/Notebook", ()),
            ("Field guide/Equipment/Compass", ()),
        ]);
        tree.expand_all();
        Self {
            exhibit: Exhibit::Basics,
            basics: BasicsScene::default(),
            choices: choices::Choices::default(),
            collections: collections::Collections::default(),
            commands: command_surface::Showcase::default(),
            editors: editors::Editors::default(),
            fields: fields::Fields::default(),
            tree,
            picked: String::new(),
            identity: identity::Showcase::default(),
            jump: ComboboxState::default(),
            loading: loading::Showcase::default(),
            media: media::Showcase::default(),
            notifications: notifications::Showcase::default(),
            progress_format_open: false,
            rating: rating::Showcase::default(),
            surfaces: surfaces::Showcase::default(),
            percent: true,
            date: DateFieldState::new(DateValue::new(2026, 12, 10)),
            surface: Surface::Closed,
            overlays: overlays::Overlays::default(),
            filter: TextEdit::new(""),
            face: IconSet::Regular,
            offset: 0,
            progress: 0.4,
            include_archived: false,
            sort_by_title: false,
        }
    }
}

impl Catalog {
    #[cfg(test)]
    pub(super) fn guide_is_selected(&self, id: &str) -> bool {
        self.tree.is_selected(id)
    }

    #[cfg(test)]
    pub(super) fn guide_check_state(&self, id: &str) -> Option<hobel_fluent::TreeCheckState> {
        self.tree.check_state(id)
    }

    pub(super) fn prepare_media(&mut self, cache: &hobel::ImageCache) {
        self.media.prepare(cache);
    }

    pub(super) fn open_collections_exhibit(&mut self) {
        self.collections.promote = true;
    }

    #[cfg(test)]
    pub(super) fn queue_order(&self, group: usize) -> Vec<&'static str> {
        self.collections.order(group)
    }

    #[cfg(test)]
    pub(super) fn source_hovering(&self) -> bool {
        self.collections.hovering()
    }

    #[cfg(test)]
    pub(super) fn imported_names(&self) -> &[String] {
        self.collections.imported()
    }

    pub(super) fn open_overlay_exhibit(&mut self) {
        self.overlays.promote = true;
    }

    pub(super) fn open_picker_exhibit(&mut self) {
        self.editors.promote = true;
    }

    pub(super) fn open_surfaces_exhibit(&mut self) {
        self.basics = BasicsScene::Surfaces;
    }

    pub(super) fn open_loading_exhibit(&mut self) {
        self.loading.promote = true;
    }

    pub(super) fn open_identity_exhibit(&mut self) {
        self.basics = BasicsScene::Identity;
    }

    pub(super) fn open_command_exhibit(&mut self) {
        self.commands.promote = true;
    }

    pub(super) fn dismiss(&mut self) {
        self.surface = Surface::Closed;
        self.overlays.dismiss();
        self.date.close_picker();
        self.choices.dismiss();
        self.editors.dismiss();
        self.collections.dismiss();
        self.commands.dismiss();
        self.fields.dismiss();
        self.identity.dismiss();
        self.media.dismiss();
        self.loading.dismiss();
        self.rating.dismiss();
        self.jump.close();
        self.progress_format_open = false;
    }
}

pub(super) fn command_shortcut(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if s.page != Page::Components || s.catalog.exhibit != Exhibit::Commands {
        return false;
    }
    command_surface::shortcut(s, event, tx)
}

pub(super) fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let changed = s.catalog.notifications.queue.poll(now, tx);
    let moved = s.catalog.media.poll(now, tx);
    loading::poll(s, now, tx) || moved || changed
}

pub(super) fn toaster(s: &State, theme: &FluentTheme, cx: &Cx<State>) -> El {
    notifications::toaster(s, theme, cx)
}

pub(super) fn view(
    s: &State,
    t: &FluentTheme,
    compact: bool,
    cx: &Cx<State>,
    layer: &mut Vec<El>,
) -> El {
    const TABS: [(Exhibit, &str, &str); 9] = [
        (Exhibit::Basics, "basics", "Basic controls"),
        (Exhibit::Inputs, "inputs", "Selection"),
        (Exhibit::Library, "library", "Trees and dates"),
        (Exhibit::Commands, "commands", "Menus and windows"),
        (Exhibit::Editors, "editors", "Pickers"),
        (Exhibit::Icons, "icons", "Icons"),
        (Exhibit::Fields, "fields", "Form editors"),
        (Exhibit::Notifications, "notifications", "Notifications"),
        (Exhibit::Media, "media", "Media"),
    ];
    let selected = TABS
        .iter()
        .position(|(exhibit, _, _)| *exhibit == s.catalog.exhibit)
        .unwrap_or(0);
    let k = t.kit(cx.system_dark());
    let content = match s.catalog.exhibit {
        Exhibit::Basics => {
            let widgets = workspace::components(s, t);
            let surfaces = surfaces::view(s, t, compact);
            let identity = identity::view(s, cx, t, layer);
            let sections = match s.catalog.basics {
                BasicsScene::Widgets => [widgets, surfaces, identity],
                BasicsScene::Surfaces => [surfaces, identity, widgets],
                BasicsScene::Identity => [identity, surfaces, widgets],
            };
            col().w_full().gap(24.0).children(sections)
        }
        Exhibit::Inputs => col().w_full().gap(8.0)
            .child(rating::view(s, t))
            .child(inputs(s, t, &k, layer)),
        Exhibit::Editors => {
            let pickers = editors::view(s, t, &k, layer);
            let choices = choices::view(s, t, layer);
            let sections = if s.catalog.editors.promote { [pickers, choices] } else { [choices, pickers] };
            col().w_full().gap(8.0).children(sections)
        }
        Exhibit::Fields => fields::view(s, t, &k, layer),
        Exhibit::Library => library(s, t, &k, layer),
        Exhibit::Commands => {
            let commands = commands(s, t, &k, layer);
            let overlays = overlays::view(s, t, &k, DrawerViewport::from_context(cx), layer);
            let command_surface = command_surface::view(s, cx, t, layer);
            let sections = if s.catalog.commands.promote {
                [command_surface, commands, overlays]
            } else if s.catalog.overlays.promote {
                [overlays, commands, command_surface]
            } else {
                [commands, command_surface, overlays]
            };
            col().w_full().gap(8.0).children(sections)
        }
        Exhibit::Icons => icons::view(s, t),
        Exhibit::Notifications => notifications::view(s, t, cx),
        Exhibit::Media => {
            let covers = media::view(s, cx, t);
            let report = loading::view(s, cx, t);
            let sections = if s.catalog.loading.promote { [report, covers] } else { [covers, report] };
            col().w_full().gap(8.0).children(sections)
        }
    };
    let mut content = Some(content);
    let tabs = TABS.into_iter().map(|(exhibit, id, title)| {
        let tab = TabItem::new(id, title);
        if exhibit == s.catalog.exhibit
            && let Some(content) = content.take()
        {
            tab.panel(col().w_full().child(content))
        } else {
            tab
        }
    });
    let orientation = if compact {
        Orientation::Vertical
    } else {
        Orientation::Horizontal
    };
    let (list, panel) = TabBar::new("exhibit", "Component categories", selected)
        .orientation(orientation)
        .tabs(tabs)
        .build_parts(t, |s: &mut State, index, _, _| {
            s.catalog.dismiss();
            s.catalog.exhibit = TABS[index].0;
        });
    col().w_full().gap(18.0).child(list).children(panel)
}

fn card(title: &str, t: &FluentTheme) -> El {
    Panel::surface(t).w_full().padding(18.0).gap(12.0).child(
        text(title)
            .font(FluentTheme::SUBTITLE)
            .color(t.text())
            .role("heading"),
    )
}

fn inputs(s: &State, t: &FluentTheme, k: &Kit, layer: &mut Vec<El>) -> El {
    let check = Checkbox::new(s.catalog.include_archived)
        .label("Include archived notes")
        .on_toggle(|s: &mut State| s.catalog.include_archived = !s.catalog.include_archived)
        .build(k)
        .key("include-archived");
    let mut order = RadioGroup::new().label("Sort notes by");
    for (label, by_title) in [("Notebook order", false), ("Title", true)] {
        order = order.item(
            RadioItem::new(label, s.catalog.sort_by_title == by_title)
                .on_select(move |s: &mut State| s.catalog.sort_by_title = by_title),
        );
    }
    let mut notes = s
        .notes
        .iter()
        .filter(|note| s.catalog.include_archived || !note.archived)
        .collect::<Vec<_>>();
    if s.catalog.sort_by_title {
        notes.sort_by_key(|note| note.name());
    }
    let preview = notes
        .into_iter()
        .map(|note| text(note.name()).color(t.secondary_text()));
    let fraction = s.catalog.progress;
    let formats = ["Percent", "Steps"];
    let readout = if s.catalog.percent {
        format!("{:.0}%", fraction * 100.0)
    } else {
        format!("{} of 20 steps", (fraction * 20.0).round() as u32)
    };
    let format = Select::new("progress-format", &formats)
        .width(140.0)
        .appearance(hobel_kit::SelectAppearance::Field)
        .label("Progress units")
        .current(Some(if s.catalog.percent {
            formats[0]
        } else {
            formats[1]
        }))
        .open(s.catalog.progress_format_open)
        .on_toggle(|s: &mut State| s.catalog.progress_format_open = !s.catalog.progress_format_open)
        .on_close(|s: &mut State| s.catalog.progress_format_open = false)
        .on_choose(|s: &mut State, value, _| {
            s.catalog.percent = value == "Percent";
            s.catalog.progress_format_open = false;
        })
        .build(k, layer);
    let slider = Slider::new("outing-progress", fraction)
        .range(0.0..=1.0)
        .step(0.05)
        .label("Trip progress")
        .value_text(readout.clone())
        .on_change(|s: &mut State, value, _| s.catalog.progress = value)
        .build(k);
    col()
        .w_full()
        .gap(8.0)
        .child(
            card("Notebook preview", t)
                .child(check)
                .child(order.build(k))
                .children(preview),
        )
        .child(
            card("Trip progress", t)
                .child(
                    row()
                        .center_y()
                        .gap(12.0)
                        .child(format)
                        .child(text(readout).color(t.text())),
                )
                .child(row().center_y().gap(12.0).child(slider).child(
                    hobel_fluent::ProgressRing::build("Trip completion", Some(fraction), 24.0, k),
                ))
                .child(
                    Progress::new(Some(fraction))
                        .label("Completed")
                        .show_value()
                        .build(k),
                ),
        )
}

fn library(s: &State, t: &FluentTheme, k: &Kit, layer: &mut Vec<El>) -> El {
    let options: Vec<_> = s
        .notes
        .iter()
        .enumerate()
        .map(|(id, note)| ComboboxOption::new(id.to_string(), note.name()))
        .collect();
    let jump = Combobox::new("jump-note", &s.catalog.jump, &options, |s: &mut State| {
        &mut s.catalog.jump
    })
    .label("Open a note")
    .placeholder("Choose a note")
    .search_placeholder("Find a note")
    .search_label("Filter notes")
    .empty_message("No matching notes")
    .on_choose(|s, id, tx| {
        if let Ok(index) = id.parse::<usize>() {
            s.go(Page::Note(index), tx);
        }
    })
    .build(k, layer);
    let tree = TreeView::new(
        |s: &State| &s.catalog.tree,
        |s: &mut State| &mut s.catalog.tree,
        |node: &FileNode<()>| node.name.as_str(),
    )
    .name("Field guide")
    .cascade_checks()
    .row(|node, row| TreeItem::new(&node.name).icon(node.icon(row.expanded.unwrap_or(false))))
    .on_select(|s: &mut State, id, _| s.catalog.picked = id.to_owned())
    .build(s, k);
    let date = DateField::new(&s.catalog.date)
        .key("outing-date")
        .label("Next outing")
        .on_edit(|s: &mut State| &mut s.catalog.date)
        .build(k, layer);
    let mut explorer = card("Field guide", t).child(tree.h(192.0));
    if !s.catalog.picked.is_empty() {
        explorer = explorer.child(text(&s.catalog.picked).color(t.secondary_text()).wrap());
    }
    let queue = collections::view(s, t, k);
    let guide = col()
        .w_full()
        .gap(8.0)
        .child(explorer)
        .child(card("Next outing", t).child(date))
        .child(card("Open a note", t).child(jump.self_start()));
    let (first, second) = if s.catalog.collections.promote {
        (queue, guide)
    } else {
        (guide, queue)
    };
    col().w_full().gap(8.0).child(first).child(second)
}

fn commands(s: &State, t: &FluentTheme, k: &Kit, layer: &mut Vec<El>) -> El {
    let point = match s.catalog.surface {
        Surface::Menu(p) => Some(p),
        _ => None,
    };
    let target = Button::new("notebook-actions", "Notebook")
        .build(t, |s: &mut State, tx| s.go(Page::Notebook, tx))
        .on_secondary_press(|s: &mut State, p, _| s.catalog.surface = Surface::Menu(p));
    let menu = context_menu("note-actions", target, point)
        .label("Notebook actions")
        .item(
            MenuItem::new("Open notebook")
                .key("action-open")
                .on_select_tx(|s: &mut State, tx| s.go(Page::Notebook, tx)),
        )
        .item(
            MenuItem::new("Create note")
                .key("action-create")
                .on_select_tx(|s: &mut State, tx| {
                    s.add_note();
                    tx.focus("note-title", true);
                }),
        )
        .on_close(|s: &mut State| s.catalog.surface = Surface::Closed)
        .build(k, layer);
    let tip = Tooltip::new("Open a separate window for temporary notes.").build(
        Button::new("scratchpad", "Open scratchpad")
            .build(t, |_: &mut State, _| scratchpad::open()),
    );
    let confirm = Button::new("confirm-create", "Create a note…")
        .build(t, |s: &mut State, _| s.catalog.surface = Surface::Dialog);
    let cancel = Button::new("cancel-create", "Cancel").build(t, |s: &mut State, tx| {
        s.catalog.surface = Surface::Closed;
        tx.focus("confirm-create", true);
    });
    let create = Button::new("accept-create", "Create note")
        .appearance(ButtonAppearance::Primary)
        .build(t, |s: &mut State, tx| {
            s.add_note();
            tx.focus("note-title", true);
        });
    Dialog::new("create-dialog", "Create a note?")
        .presence(Some(t.transition(hobel_fluent::FluentTransition::Overlay)))
        .open(matches!(s.catalog.surface, Surface::Dialog))
        .description("A blank note will open in your notebook.")
        .fit()
        .width(420.0)
        .click_outside(false)
        .close_button(false)
        .footer(
            row()
                .w_full()
                .justify_end()
                .padding(16.0)
                .gap(8.0)
                .child(cancel)
                .child(create),
        )
        .on_close(|s: &mut State| s.catalog.surface = Surface::Closed)
        .build(k, layer);
    col()
        .w_full()
        .gap(8.0)
        .child(
            card("Context menu", t)
                .child(
                    text("Right-click Notebook or press Shift+F10 for note commands.")
                        .color(t.secondary_text())
                        .wrap(),
                )
                .child(menu.self_start()),
        )
        .child(card("Content dialog", t).child(confirm.self_start()))
        .child(card("Secondary window", t).child(tip.self_start()))
}
