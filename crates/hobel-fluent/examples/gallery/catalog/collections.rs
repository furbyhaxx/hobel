//! Sortable groups and desktop file drop in the Field Notes catalog.

use hobel::{El, col, text};
use hobel_fluent::{FileDropZone, FluentTheme, ListRow, controls::*};
use hobel_kit::Kit;

use super::{State, card};

const GROUPS: [(&str, &str); 2] = [("plan", "Planning"), ("review", "Ready to review")];

#[derive(Clone, Copy)]
struct Note {
    id: &'static str,
    label: &'static str,
}

impl Note {
    const fn new(id: &'static str, label: &'static str) -> Self {
        Self { id, label }
    }
}

pub(super) struct Collections {
    order: [Vec<Note>; 2],
    sorter: SortableState,
    hovered: bool,
    imported: Vec<String>,
    selection: Option<String>,
    pub(super) promote: bool,
}

impl Default for Collections {
    fn default() -> Self {
        Self {
            order: [
                vec![
                    Note::new("riverbank", "Riverbank"),
                    Note::new("ridge", "North ridge"),
                    Note::new("bay", "Sheltered bay"),
                    Note::new("bridge", "Stone bridge"),
                    Note::new("woodland", "East woodland"),
                ],
                vec![
                    Note::new("beacon", "Beacon path"),
                    Note::new("meadow", "Lower meadow"),
                ],
            ],
            sorter: SortableState::default(),
            hovered: false,
            imported: Vec::new(),
            selection: None,
            promote: false,
        }
    }
}

impl Collections {
    fn apply(&mut self, movement: SortableMove) {
        let group = |key: Option<&str>| GROUPS.iter().position(|(id, _)| Some(*id) == key);
        let (Some(from), Some(to)) = (
            group(movement.from_group.as_deref()),
            group(movement.to_group.as_deref()),
        ) else {
            return;
        };
        if self.order[from]
            .get(movement.from_index)
            .map(|note| note.id)
            != Some(movement.item_id.as_str())
            || movement.to_index > self.order[to].len() - usize::from(from == to)
        {
            return;
        }
        let item = self.order[from].remove(movement.from_index);
        self.order[to].insert(movement.to_index, item);
    }

    pub(super) fn dismiss(&mut self) {
        self.sorter = SortableState::default();
        self.hovered = false;
    }

    #[cfg(test)]
    pub(super) fn order(&self, group: usize) -> Vec<&'static str> {
        self.order[group].iter().map(|note| note.id).collect()
    }

    #[cfg(test)]
    pub(super) fn hovering(&self) -> bool {
        self.hovered
    }

    #[cfg(test)]
    pub(super) fn imported(&self) -> &[String] {
        &self.imported
    }
}

pub(super) fn view(s: &State, theme: &FluentTheme, k: &Kit) -> El {
    let state = &s.catalog.collections;
    let groups = GROUPS
        .into_iter()
        .zip(&state.order)
        .map(|((key, label), notes)| {
            SortableGroup::new(key, label).items(notes.iter().copied().map(|note| {
                let content = ListRow::new(note.label)
                    .icon(&hobel_icons::FILE_TEXT)
                    .build(theme)
                    .fill(theme.canvas())
                    .radius(4.0);
                SortableItem::new(note.id, note.label, content)
            }))
        });
    let sorter = SortableList::new("outing-queue")
        .label("Outing queue")
        .state(&state.sorter, |s: &mut State| {
            &mut s.catalog.collections.sorter
        })
        .groups(groups)
        .scrollable(true)
        .on_move(|s: &mut State, movement| s.catalog.collections.apply(movement))
        .build(k)
        .h(274.0);

    let body = text("Drop Markdown or plain-text files here.")
        .font(FluentTheme::BODY)
        .color(theme.text())
        .wrap();
    let drop_zone = FileDropZone::new("source-drop", "Add source files", &["md", "txt"], body)
        .hovered(state.hovered)
        .build(
            theme,
            |s: &mut State, inside, _| s.catalog.collections.hovered = inside,
            |s: &mut State, paths, _| {
                let files = &mut s.catalog.collections.imported;
                for name in paths
                    .iter()
                    .filter_map(|path| path.file_name().and_then(|name| name.to_str()))
                {
                    if !files.iter().any(|file| file == name) {
                        files.push(name.to_owned());
                    }
                }
            },
        );
    let mut files = List::new()
        .active(None)
        .empty_message("No source files yet");
    for name in &state.imported {
        let selected = state.selection.as_deref() == Some(name.as_str());
        let value = name.clone();
        files = files.item(
            ListItem::new(name)
                .key(name)
                .selected(selected)
                .content(
                    ListRow::new(name)
                        .icon(&hobel_icons::FILE_TEXT)
                        .build(theme),
                )
                .on_select(move |s: &mut State, _| {
                    s.catalog.collections.selection = Some(value.clone())
                }),
        );
    }
    col()
        .w_full()
        .gap(8.0)
        .child(
            card("Outing queue", theme)
                .child(
                    text("Drag notes between groups, or press Space to lift a focused note.")
                        .font(FluentTheme::BODY)
                        .color(theme.secondary_text())
                        .wrap(),
                )
                .child(sorter),
        )
        .child(
            card("Source files", theme)
                .child(drop_zone)
                .child(files.build(k)),
        )
}
