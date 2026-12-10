//! Interactive exhibits built with the public Fluent and Rune APIs.
use super::{Page, State, workspace};
use rune::{El, PointerPress, TextEdit, col, row, text};
use rune_fluent::icons::IconSet;
use rune_fluent::{Button, ButtonAppearance, FluentTheme, Panel, controls::*};
use rune_kit::Kit;

mod icons;
mod scratchpad;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Exhibit {
    #[default]
    Basics,
    Inputs,
    Library,
    Commands,
    Icons,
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
    tree: TreeModel<FileNode<()>>,
    picked: String,
    date: DateFieldState,
    surface: Surface,
    tip_hover: bool,
    tip_focus: bool,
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
            tree,
            picked: String::new(),
            date: DateFieldState::new(DateValue::new(2026, 12, 10)),
            surface: Surface::Closed,
            tip_hover: false,
            tip_focus: false,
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
    pub(super) fn dismiss(&mut self) {
        self.surface = Surface::Closed;
        self.tip_hover = false;
        self.tip_focus = false;
        self.date.close_picker();
    }
}

pub(super) fn view(s: &State, t: &FluentTheme, dark: bool, layer: &mut Vec<El>) -> El {
    let mut tabs = row().w_full().flex_wrap().gap(6.0);
    for (exhibit, key, title) in [
        (Exhibit::Basics, "basics", "Basic controls"),
        (Exhibit::Inputs, "inputs", "Selection and range"),
        (Exhibit::Library, "library", "Trees and dates"),
        (Exhibit::Commands, "commands", "Menus and windows"),
        (Exhibit::Icons, "icons", "Icon catalog"),
    ] {
        let active = s.catalog.exhibit == exhibit;
        let button = Button::new(format!("show-{key}"), title)
            .appearance(if active {
                ButtonAppearance::Primary
            } else {
                ButtonAppearance::Secondary
            })
            .build(t, move |s: &mut State, _| {
                s.catalog.dismiss();
                s.catalog.exhibit = exhibit;
            });
        tabs = tabs.child(if active {
            button.current(rune::Current::Page)
        } else {
            button
        });
    }
    let k = t.kit(dark);
    let content = match s.catalog.exhibit {
        Exhibit::Basics => workspace::components(s, t),
        Exhibit::Inputs => inputs(s, t, &k),
        Exhibit::Library => library(s, t, &k, layer),
        Exhibit::Commands => commands(s, t, &k, layer),
        Exhibit::Icons => icons::view(s, t),
    };
    col().w_full().gap(18.0).child(tabs).child(content)
}

fn card(title: &str, t: &FluentTheme) -> El {
    Panel::surface(t).w_full().padding(18.0).gap(12.0).child(
        text(title)
            .font(FluentTheme::SUBTITLE)
            .color(t.text())
            .role("heading"),
    )
}

fn inputs(s: &State, t: &FluentTheme, k: &Kit) -> El {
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
    let slider = Slider::new("outing-progress", fraction)
        .range(0.0..=1.0)
        .step(0.05)
        .label("Trip progress")
        .value_text(format!("{:.0}%", fraction * 100.0))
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
            card("Trip progress", t).child(slider).child(
                Progress::new(Some(fraction))
                    .label("Completed")
                    .show_value()
                    .build(k),
            ),
        )
}

fn library(s: &State, t: &FluentTheme, k: &Kit, layer: &mut Vec<El>) -> El {
    let tree = Tree::new(
        |s: &State| &s.catalog.tree,
        |s: &mut State| &mut s.catalog.tree,
        |node: &FileNode<()>| node.name.as_str(),
    )
    .name("Field guide")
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
    col()
        .w_full()
        .gap(8.0)
        .child(explorer)
        .child(card("Next outing", t).child(date))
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
    let trigger = Button::new("scratchpad", "Open scratchpad")
        .build(t, |_: &mut State, _| scratchpad::open())
        .hover_delays(
            std::time::Duration::from_millis(400),
            std::time::Duration::ZERO,
        )
        .on_hover_change(|s: &mut State, inside, _| s.catalog.tip_hover = inside)
        .on_focus_change(|s: &mut State, inside, _| s.catalog.tip_focus = inside);
    let tip = Tooltip::new("scratchpad-tip")
        .trigger(trigger)
        .open(s.catalog.tip_hover || s.catalog.tip_focus)
        .text(k, "Open a separate window for temporary notes.")
        .build(k, layer);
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
