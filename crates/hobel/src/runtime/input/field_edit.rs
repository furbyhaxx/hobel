//! Configure an app-owned text model and deliver its edit and selection callbacks.

use super::*;

impl RuntimeCore {
    #[inline]
    pub(crate) fn with_focused(&mut self, app: &mut dyn AppDriver, f: impl FnOnce(&mut crate::edit::TextEdit) -> EditOutcome, tx: &mut Tx) -> bool {
        self.edit_field(app, None, |state, access, _| f(&mut access.edit(state)), tx)
    }

    /// [`Self::with_focused`] for an edit that needs the app state (an app's paste hook).
    #[inline]
    pub(in crate::runtime) fn with_focused_state(&mut self, app: &mut dyn AppDriver, f: impl FnOnce(crate::states::States<'_>, &crate::el::EditFn, &mut Tx) -> EditOutcome, tx: &mut Tx) -> bool {
        self.edit_field(app, None, f, tx)
    }

    #[inline]
    pub(super) fn edit_field(
        &mut self,
        app: &mut dyn AppDriver,
        index: Option<usize>,
        f: impl FnOnce(crate::states::States<'_>, &crate::el::EditFn, &mut Tx) -> EditOutcome,
        tx: &mut Tx,
    ) -> bool {
        let mut f = Some(f);
        self.edit_field_dyn(app, index, &mut |state, access, tx| f.take().expect("field edit runs once")(state, access, tx), tx)
    }

    fn edit_field_dyn(
        &mut self,
        app: &mut dyn AppDriver,
        index: Option<usize>,
        f: &mut dyn FnMut(crate::states::States<'_>, &crate::el::EditFn, &mut Tx) -> EditOutcome,
        tx: &mut Tx,
    ) -> bool {
        let (input, focused) = if let Some(i) = index {
            (self.tree.nodes[i].input.as_deref(), self.focused_index() == Some(i))
        } else {
            if self.focused_input_disabled() { return false; }
            (self.focused_input(), true)
        };
        let Some(i) = input else { return false };
        let Some(access) = i.access.clone() else { return false };
        let (submit, change, selection_change) = (i.submit.clone(), i.change.clone(), i.selection_change.clone());
        let (animate_layout, secure) = (i.animate_layout, i.edit.is_secure());
        let (saved_concealed, saved_replacements, saved_byte_order) = {
            let mut edit = access.edit(app.states());
            edit.set_single_line(i.single_line);
            edit.set_max_len(i.max_len);
            if secure && !edit.is_secure() { edit.set_secure(true); }
            if let Some(rev) = i.revealed_override { edit.set_revealed(rev); }
            if let Some(line_home_end) = i.line_home_end_override { edit.set_line_home_end(line_home_end); }
            let sc = i.concealed_override.as_ref().map(|ranges| {
                let prev = edit.concealed().to_vec();
                edit.set_concealed(ranges.clone());
                prev
            });
            let sr = i.replacements_override.as_ref().map(|reps| {
                let prev = edit.replacements().to_vec();
                edit.set_replacements(reps.clone());
                prev
            });
            let sb = i.byte_order_override.map(|bo| {
                let prev = edit.is_byte_order();
                edit.set_byte_order(bo);
                prev
            });
            (sc, sr, sb)
        };
        if focused { self.edit.input_click.clear_last(); }
        let (before, before_sel) = {
            let edit = access.edit(app.states());
            (change.as_ref().map(|_| zeroize::Zeroizing::new(edit.text.clone())), edit.carets())
        };
        let prev_commit = tx.commit;
        let mut out = f(app.states(), &access, tx);
        let changed = {
            let mut edit = access.edit(app.states());
            if let Some(prev) = saved_concealed { edit.set_concealed(prev); }
            if let Some(prev) = saved_replacements { edit.set_replacements(prev); }
            if let Some(prev) = saved_byte_order { edit.set_byte_order(prev); }
            before.as_ref().map(|s| s.as_str()) != Some(edit.text.as_str())
        };
        // Submit and Escape's blur act once per press; held keys still type, move and delete.
        if tx.key_repeat { out.submit = false; out.blur = false; }
        // Typing is the user's own hand: no animation.
        tx.commit = tx.commit.snap(!animate_layout);
        if focused {
            self.edit.caret_follow = true;
            self.edit.caret_blink.activity();
        }
        if let Some(change) = change
            && changed
        {
            change(app.states(), tx);
            access.edit(app.states()).mark_edited();
        }
        let (after_sel, _has_sel) = {
            let e = access.edit(app.states());
            (e.carets(), e.has_any_selection())
        };
        if before_sel != after_sel {
            if let Some(selection_change) = selection_change {
                selection_change(app.states(), tx);
            }
            #[cfg(any(target_os = "linux", test))]
            if focused && !secure && _has_sel {
                self.primary_selection_changed();
            }
        }
        if let Some(c) = out.copy {
            tx.copy(c);
        }
        let submit = submit.filter(|_| out.submit);
        let path = submit.as_ref().and_then(|_| self.kbd.focus.owned());
        #[cfg(any(target_os = "android", test))]
        if submit.is_some() && let Some(i) = self.focused_index() {
            self.record_android_autofill_submit(app, i);
        }
        if out.blur {
            self.set_focus(app, None, self.kbd.focus.keyboard());
        }
        if let Some(sub) = submit {
            if let Some(path) = path { log_event!(self, "submit {path}"); }
            tx.commit = tx.commit.animated();
            sub(app.states(), tx);
        } else if out.submit {
            // A field with nothing to submit passes Return to the default button, as in a sheet.
            let layer_scope = self.active_key_layer().filter(|&l| self.focus_inside_layer(l));
            if !self.press_default_button_in(app, tx, layer_scope) && layer_scope.is_some() {
                tx.commit = prev_commit;
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "field_edit_tests.rs"]
mod tests;
