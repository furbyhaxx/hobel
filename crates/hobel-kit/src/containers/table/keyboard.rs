//! Routes table key events to row selection, cell navigation and activation.

use std::rc::Rc;

use hobel::{El, Key, KeyEvent, Tx};

use super::super::{KeyOutcome, TableColumn};
use super::TableHandlers;

impl<S: 'static> TableHandlers<S> {
    pub(super) fn bind_navigation(
        &self,
        root: El,
        wide_scroll: Option<(String, f32)>,
        grid_columns: Option<Rc<Vec<TableColumn>>>,
    ) -> El {
        let (get_mut, len, row_id) = (self.get_mut.clone(), self.len.clone(), self.row_id.clone());
        let (on_select, on_open) = (self.on_select.clone(), self.on_open.clone());
        root.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
            let n = len(s);
            if let Some(columns) = &grid_columns {
                if ev.key == Key::Escape && ev.mods == Default::default() {
                    let state = get_mut(s);
                    if state.selected_len() > 0 {
                        state.clear_selection();
                        // Focus stays on the same cell, so there is no new focus announcement.
                        tx.announce(hobel::labels::label(hobel::Label::SelectionCleared), hobel::LiveRegion::Polite);
                        return true;
                    }
                }
                let mut state = std::mem::take(get_mut(s));
                let handled = state.step_cell(ev, columns, n, &|i| row_id(s, i), tx);
                *get_mut(s) = state;
                if handled {
                    return true;
                }
            }
            if let Some((vp, total_w)) = &wide_scroll
                && get_mut(s).handle_horizontal_key(ev, vp, *total_w, tx)
            {
                return true;
            }
            let mut st = std::mem::take(get_mut(s));
            let out = st.handle_key(ev, n, &|j| row_id(s, j), tx);
            if matches!(out, KeyOutcome::Moved)
                && let Some(columns) = &grid_columns
            {
                st.reveal_active_cell(columns, tx);
            }
            let cursor = st.cursor.clone();
            *get_mut(s) = st;
            match out {
                KeyOutcome::Ignored => false,
                KeyOutcome::Handled => true,
                KeyOutcome::Moved => {
                    if let (Some(f), Some(id)) = (&on_select, cursor) {
                        f(s, &id, tx);
                    }
                    true
                }
                KeyOutcome::Open(r) => {
                    if let Some(f) = &on_open {
                        let id = row_id(s, r).into_owned();
                        f(s, &id, tx);
                    }
                    true
                }
            }
        })
    }
}
