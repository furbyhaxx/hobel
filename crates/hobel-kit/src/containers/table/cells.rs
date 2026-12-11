//! Stable cell identity and horizontal keyboard navigation.

use hobel::{Direction, Key, KeyEvent, Tx};

use super::{IdAt, TableColumn, TableState};

pub(super) fn cell_key(row: &str, column: &str) -> String {
    format!("cell-{}-{row}{column}", row.len())
}

impl TableState {
    pub(super) fn active_column<'a>(&self, columns: &'a [TableColumn]) -> Option<&'a str> {
        let id = self.active_column.as_deref();
        columns
            .iter()
            .find(|column| Some(column.id.as_str()) == id)
            .or_else(|| columns.first())
            .map(|column| column.id.as_str())
    }

    pub(super) fn reveal_active_cell(&self, columns: &[TableColumn], tx: &mut Tx) {
        if let (Some(row), Some(column)) = (&self.cursor, self.active_column(columns)) {
            tx.scroll_into_view_in(&self.key, cell_key(row, column));
        }
    }

    pub(super) fn step_cell(
        &mut self,
        event: &KeyEvent,
        columns: &[TableColumn],
        rows: usize,
        id_at: &IdAt<'_>,
        tx: &mut Tx,
    ) -> bool {
        if event.mods != Default::default() || rows == 0 || columns.is_empty() {
            return false;
        }
        let right = match event.key {
            Key::Left => false,
            Key::Right => true,
            _ => return false,
        };
        let forward = right != (tx.key_direction() == Direction::Rtl);
        let row = self.cursor_row(rows, id_at);
        let column =
            columns.iter().position(|column| Some(column.id.as_str()) == self.active_column(columns)).unwrap_or(0);
        let target = match (row.is_some(), forward) {
            (false, true) => 0,
            (false, false) => columns.len() - 1,
            (true, true) => (column + 1).min(columns.len() - 1),
            (true, false) => column.saturating_sub(1),
        };
        if row.is_none() {
            self.cursor = Some(id_at(0).into_owned());
            self.cursor_hint.set(0);
        }
        self.active_column = Some(columns[target].id.clone());
        self.reveal_active_cell(columns, tx);
        true
    }
}
