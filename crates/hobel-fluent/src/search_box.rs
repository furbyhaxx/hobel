//! A single-line search field using Hobel's editing and IME support.

use hobel::{Align, El, Key, TextEdit, col, el, icon, row, text_input};
use hobel_kit::headless;

use crate::FluentTheme;

/// A search box that displays and edits an app-owned text model.
pub struct SearchBox;

impl SearchBox {
    /// Mount this suggestion surface at the window root. The list and optional footer
    /// follow the measured input width and pointer selection keeps its editing focus.
    pub fn suggestions(anchor: &str, list: El, footer: Option<El>, theme: &FluentTheme) -> El {
        col()
            .dropdown(anchor, 0.0)
            .no_window_drag()
            .fill(theme.surface())
            .corners([0.0, 0.0, 8.0, 8.0])
            .outline(1.0, -1.0, super::Panel::separator_color(theme))
            .preserve_focus_on_press(true)
            .child(list)
            .children(footer)
    }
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
        Self::with_input(
            key,
            placeholder,
            clear_label,
            edit,
            theme,
            access,
            |input| input,
        )
    }

    /// Configure the live textbox itself, for example with listbox relationships,
    /// composition-aware key handling and an input-change callback for suggestions.
    pub fn with_input<S: 'static>(
        key: &str,
        placeholder: &str,
        clear_label: &str,
        edit: &TextEdit,
        theme: &FluentTheme,
        access: fn(&mut S) -> &mut TextEdit,
        configure: impl FnOnce(El) -> El,
    ) -> El {
        Self::with_clear_changed(
            key,
            placeholder,
            clear_label,
            edit,
            theme,
            access,
            configure,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn with_clear_changed<S: 'static>(
        key: &str,
        placeholder: &str,
        clear_label: &str,
        edit: &TextEdit,
        theme: &FluentTheme,
        access: fn(&mut S) -> &mut TextEdit,
        configure: impl FnOnce(El) -> El,
        changed: Option<fn(&mut S, &mut hobel::Tx)>,
    ) -> El {
        let clear = (!edit.text.is_empty()).then(|| {
            let input = key.to_owned();
            let visual = el()
                .key(format!("{key}-clear"))
                .size(24.0, 24.0)
                .center()
                .radius(5.0)
                .cursor(hobel::Cursor::Pointer)
                .hover(theme.text().alpha(0.10))
                .focus_ring(2.0, -1.0, theme.focus)
                .child(
                    icon(&hobel_icons::X, 13.0)
                        .color(theme.text())
                        .a11y_hidden(),
                );
            headless::Button::new(visual)
                .label(clear_label)
                .on_press_tx(move |state: &mut S, tx| {
                    access(state).clear();
                    if let Some(changed) = changed {
                        changed(state, tx);
                    }
                    tx.focus(&input, true);
                })
                .build()
        });
        row()
            .w_full()
            .min_w(0.0)
            .h(theme.scaled_height(34.0))
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(17.0)
            .fill(theme.surface())
            .outline(1.0, -1.0, super::Panel::separator_color(theme))
            .focus_within_underline(2.0, theme.accent())
            .child(
                icon(&hobel_icons::SEARCH, 15.0)
                    .color(theme.secondary_text())
                    .a11y_hidden(),
            )
            .child(configure(
                text_input(edit, theme.scaled_text(FluentTheme::BODY))
                    .key(key)
                    .label(placeholder)
                    .placeholder(placeholder, theme.secondary_text())
                    .color(theme.text())
                    .selection_style(theme.text_selection())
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
                        if event.key == Key::Escape
                            && edit.preedit().is_none()
                            && !edit.text.is_empty()
                        {
                            edit.clear();
                            return true;
                        }
                        false
                    }),
            ))
            .children(clear)
    }
}
