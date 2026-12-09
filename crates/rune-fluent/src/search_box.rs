//! A single-line search field using Rune's editing and IME support.

use rune::{Align, El, Key, TextEdit, el, icon, row, text_input};
use rune_kit::headless;

use crate::FluentTheme;

/// A search box that displays and edits an app-owned text model.
pub struct SearchBox;

impl SearchBox {
    /// The placeholder is also the field's accessible name. Supply the clear button's
    /// accessible name in the app's language. The caller displays results.
    pub fn field<S: 'static>(
        key: &str,
        placeholder: &str,
        clear_label: &str,
        edit: &TextEdit,
        theme: &FluentTheme,
        access: fn(&mut S) -> &mut TextEdit,
    ) -> El {
        let clear = (!edit.text.is_empty()).then(|| {
            let input = key.to_owned();
            let visual = el()
                .key(format!("{key}-clear"))
                .size(24.0, 24.0)
                .center()
                .radius(5.0)
                .hover(theme.text().alpha(0.10))
                .focus_ring(2.0, -1.0, theme.focus)
                .child(icon(&rune_icons::X, 13.0).color(theme.text()).a11y_hidden());
            headless::Button::new(visual)
                .label(clear_label)
                .on_press_tx(move |state: &mut S, tx| {
                    *access(state) = TextEdit::new("");
                    tx.focus(&input, true);
                })
                .build()
        });
        row()
            .w_full()
            .min_w(0.0)
            .h(34.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(7.0)
            .fill(theme.surface())
            .outline(1.0, -1.0, super::Panel::separator_color(theme))
            .focus_within_ring(2.0, -1.0, theme.accent())
            .child(
                icon(&rune_icons::SEARCH, 15.0)
                    .color(theme.secondary_text())
                    .a11y_hidden(),
            )
            .child(
                text_input(edit, FluentTheme::BODY)
                    .key(key)
                    .label(placeholder)
                    .placeholder(placeholder, theme.secondary_text())
                    .color(theme.text())
                    .caret_color(theme.text())
                    .no_focus_ring()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .h_full()
                    .align_y(Align::Center)
                    .single_line()
                    .on_edit(access)
                    .on_input_key(move |state: &mut S, event, _| {
                        let edit = access(state);
                        if event.key == Key::Escape && !edit.text.is_empty() {
                            *edit = TextEdit::new("");
                            return true;
                        }
                        false
                    }),
            )
            .children(clear)
    }
}
