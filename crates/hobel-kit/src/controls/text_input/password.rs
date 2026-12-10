//! Secure single-line editing with a reveal action in the trailing slot.

use hobel::{El, TextEdit};
use std::rc::Rc;

use super::TextInput;
use crate::{State, headless};

impl TextInput {
    /// Makes this a secure editor with a reveal button. The field's key must match the
    /// key in the field binding when one is supplied. Start the app model with
    /// [`TextEdit::secure`] so secrets are protected before the first mount.
    ///
    /// Revealing is visual only. Activation returns focus to the editor, which
    /// conceals the text again when it loses focus, including window deactivation.
    /// This uses the input's blur handler and trailing accessory slot.
    pub fn password_reveal<S: 'static>(
        mut self,
        key: impl Into<String>,
        label: impl Into<String>,
        button: El,
        edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    ) -> Self {
        let key = key.into();
        let lens = Rc::new(edit);
        let blur = lens.clone();
        let bind = lens.clone();
        let focus = key.clone();
        let button = headless::Button::new(button.preserve_focus_on_press(true))
            .label(label)
            .disabled(self.state == State::Disabled)
            .on_press_tx(move |s, tx| {
                let edit = lens(s);
                edit.set_revealed(!edit.is_revealed());
                tx.focus(focus.clone(), tx.focus_visible());
            })
            .build();
        self.edits.visual(move |e| e.key(key));
        self = self.secure().trailing(button);
        self.edits.blur(move |s, _| blur(s).set_revealed(false));
        self.on_edit(move |s| bind(s))
    }
}
