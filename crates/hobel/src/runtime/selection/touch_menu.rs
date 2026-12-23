//! What Android's floating text toolbar does to the live selection: re-opening the toolbar for the
//! focused field or `El::selectable` text, and collapsing the selection when Back closes it.
#![cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]

use super::*;

impl RuntimeCore {
    /// Queues a fresh native text menu (`text_menu: true`) for the currently focused field or
    /// non-empty `El::selectable` selection without moving the caret or selection. Used when
    /// reopening the Android floating `ActionMode` after a handle drag, Select All, or tapping
    /// the caret handle.
    pub(crate) fn open_selection_text_menu(&mut self, app: &mut dyn AppDriver) -> bool {
        if self.front_is_text_menu() {
            // Can't fail: a front menu is open (no `NotOpen`) and a cancel picks no item.
            self.resolve_popup(app, None).ok();
        }
        if let Some(i) = self.focused_index()
            && !self.subtree_exiting(i)
            && !self.node_disabled(i)
            && self.tree.nodes[i].input.as_deref().is_some_and(|inp| inp.access.is_some() && inp.edit.preedit().is_none())
        {
            let path = self.tree.nodes[i].path.clone();
            let Some((menu, field)) = self.build_field_menu(app, i, path, (0.0, 0.0), None) else {
                return false;
            };
            self.host.popups.push_back(crate::popup_menu::Request {
                menu,
                anchor: crate::PopupAnchor::Point(0.0, 0.0),
                on_pick: Box::new(|_, _, _| {}),
                field: Some(Box::new(field)),
                text_menu: true,
            });
            return true;
        }
        let Some((text, html)) = self.copy_content(app) else {
            return false;
        };
        let Some(menu) = link_menu::build_context_menu(link_menu::ContextMenuTarget {
            has_link: false,
            has_on_link: false,
            image: None,
            selectable: true,
            copy_enabled: true,
        }) else {
            return false;
        };
        self.host.popups.push_back(crate::popup_menu::Request {
            menu,
            anchor: crate::PopupAnchor::Point(0.0, 0.0),
            on_pick: Box::new(move |_, picked, tx| {
                if picked == Some("copy") {
                    tx.copy_text_or_html(text, html);
                }
            }),
            field: None,
            text_menu: true,
        });
        true
    }

    /// Collapses the selection as Back closing Android's text toolbar does in a `TextView`: the
    /// focused field's range becomes a caret at its moving end, and `El::selectable` text loses
    /// its selection. Returns whether anything changed.
    pub(crate) fn collapse_touch_selection(&mut self, app: &mut dyn AppDriver) -> bool {
        if let Some(i) = self.focused_index()
            && let Some(inp) = self.tree.nodes[i].input.as_deref()
            && let Some(access) = inp.access.clone()
        {
            let selection_change = inp.selection_change.clone();
            let mut e = access.edit(app.states());
            if e.preedit().is_some() || e.anchor == e.focus {
                return false;
            }
            let focus = e.focus;
            e.set_caret(focus);
            e.break_history_group();
            drop(e);
            self.field_selection_changed(app, selection_change);
            return true;
        }
        if !self.has_nonempty_selection() {
            return false;
        }
        self.clear_text_selection();
        true
    }
}

#[cfg(test)]
#[path = "touch_menu_tests.rs"]
mod tests;
