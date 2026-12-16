//! Virtualized archive and a read-only storage summary.

use super::state::{Page, State};
use hobel::{El, Tx, col, text};
use hobel_fluent::{DataGrid, FluentTheme, Table};
use hobel_kit::{Cell, SortDir, Table as KitTable, TableColumn};
use std::rc::Rc;

pub(super) fn view(s: &State, theme: &FluentTheme, dark: bool) -> El {
    let mut indices: Vec<_> = s
        .notes
        .iter()
        .enumerate()
        .filter_map(|(index, note)| note.archived.then_some(index))
        .collect();
    if let Some((column, direction)) = s.archive_grid.sort() {
        indices.sort_by(|&a, &b| {
            let (a, b) = (&s.notes[a], &s.notes[b]);
            let order = if column == "words" {
                a.body
                    .text
                    .split_whitespace()
                    .count()
                    .cmp(&b.body.text.split_whitespace().count())
            } else {
                a.name().cmp(b.name())
            };
            if direction == SortDir::Descending {
                order.reverse()
            } else {
                order
            }
        });
    }
    let count = indices.len();
    let indices = Rc::new(indices);
    let keys = Rc::clone(&indices);
    let viewport = if count == 0 {
        text("The archive is empty.").color(theme.secondary_text())
    } else {
        let grid = KitTable::new(
            |s: &State| &s.archive_grid,
            |s: &mut State| &mut s.archive_grid,
            move |_| count,
            move |_, row| format!("note-{}", keys[row]).into(),
        )
        .name("Archived notes")
        .column(
            TableColumn::new("title", "Note")
                .flex(1.0)
                .min(200.0)
                .sortable(),
        )
        .column(
            TableColumn::new("words", "Words")
                .width(theme.scaled_height(100.0))
                .sortable(),
        )
        .cell(move |s, row, column| {
            let note = &s.notes[indices[row]];
            match column {
                "words" => Cell::text(note.body.text.split_whitespace().count().to_string()),
                _ => Cell::text(note.name()),
            }
        })
        .on_open(open_note);
        DataGrid::new(grid).build(s, theme, dark).h(320.0)
    };
    let summary = KitTable::new(
        |s: &State| &s.archive_summary,
        |s: &mut State| &mut s.archive_summary,
        |_| 1,
        |_, _| "archive-count".into(),
    )
    .name("Archive summary")
    .column(
        TableColumn::new("collection", "Collection")
            .flex(1.0)
            .min(130.0),
    )
    .column(TableColumn::new("count", "Notes").width(100.0))
    .cell(move |_, _, column| match column {
        "count" => Cell::text(count.to_string()),
        _ => Cell::text("Archive"),
    });
    col()
        .w_full()
        .gap(16.0)
        .child(Table::new(summary).build(s, theme, dark).h(theme.scaled_height(72.0)))
        .child(viewport)
}

fn open_note(s: &mut State, id: &str, tx: &mut Tx) {
    if let Some(index) = id.strip_prefix("note-")
        .and_then(|index| index.parse::<usize>().ok())
        .filter(|&i| s.notes.get(i).is_some_and(|note| note.archived))
    {
        s.go(Page::Note(index), tx);
        tx.focus("note-title", true);
    }
}
