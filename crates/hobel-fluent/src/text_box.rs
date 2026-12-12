//! Fluent's focus treatment applies to pointer, keyboard and IME editing.
use crate::FluentTheme;
use hobel::{Align, Cursor, El, TextEdit, el, icon, row};
use hobel_kit::{FieldBinding, Kit, NumberField, TextInput};

pub struct TextBox;

impl TextBox {
    /// Builds a Hobel Kit input with Fluent field chrome and optional visible field semantics.
    pub fn build(
        input: TextInput,
        theme: &FluentTheme,
        kit: &Kit,
        binding: Option<&FieldBinding>,
    ) -> El {
        input
            .selection_style(theme.text_selection())
            .build_with(kit, binding, paint(theme, kit))
    }

    /// Single-line filter with a decorative trailing search glyph, as used in Settings lists.
    pub fn search(input: El, theme: &FluentTheme) -> El {
        el().w_full()
            .min_w(0.0)
            .h(32.0)
            .child(
                Self::style(
                    input.single_line().align_y(Align::Center).w_full().h_full(),
                    theme,
                )
                .pr(32.0),
            )
            .child(
                icon(&hobel_icons::SEARCH, 14.0)
                    .pin(None, Some(9.0), Some(9.0), None)
                    .color(theme.field_hint())
                    .a11y_hidden(),
            )
    }

    /// Style a Hobel text input, preserving its edit model, key handlers and semantics.
    pub fn style(input: El, theme: &FluentTheme) -> El {
        input
            .px(10.0)
            .radius(4.0)
            .fill(theme.field_fill)
            .border(1.0, theme.field_stroke)
            .hover_fill(theme.surface())
            .focus_within_flat()
            .focus_within_underline(
                2.0,
                if theme.forced_colors() {
                    theme.focus()
                } else {
                    theme.accent()
                },
            )
            .selection_style(theme.text_selection())
            .color(theme.text())
            .caret_color(theme.text())
    }
}

/// A multiline editor using Hobel Kit's wrapping, sizing and scrolling.
pub struct TextArea;

impl TextArea {
    pub fn build(
        input: hobel_kit::TextArea,
        theme: &FluentTheme,
        kit: &Kit,
        binding: Option<&FieldBinding>,
    ) -> El {
        input
            .enter_inserts_newline()
            .selection_style(theme.text_selection())
            .build_with(kit, binding, paint(theme, kit))
    }
}

/// An editable number with optional inline minus and plus buttons.
pub struct NumberBox;

impl NumberBox {
    pub fn build(
        input: NumberField,
        theme: &FluentTheme,
        kit: &Kit,
        binding: Option<&FieldBinding>,
    ) -> El {
        input
            .selection_style(theme.text_selection())
            .build_with(kit, binding, paint(theme, kit))
    }
}

/// A number editor with decrement and increment arrows.
pub struct SpinButton;

impl SpinButton {
    pub fn build(
        input: NumberField,
        theme: &FluentTheme,
        kit: &Kit,
        binding: Option<&FieldBinding>,
    ) -> El {
        NumberBox::build(
            input.stepper_icons(&hobel_icons::CHEVRON_DOWN, &hobel_icons::CHEVRON_UP),
            theme,
            kit,
            binding,
        )
    }
}

/// A secure editor whose reveal button returns focus to the input.
pub struct PasswordBox;

impl PasswordBox {
    /// Initialize the edit model with `TextEdit::secure()` before storing any password.
    pub fn build<S: 'static>(
        edit: &TextEdit,
        binding: &FieldBinding,
        theme: &FluentTheme,
        kit: &Kit,
        lens: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    ) -> El {
        let (label, glyph) = if edit.is_revealed() {
            ("Hide password", &hobel_icons::EYE_OFF)
        } else {
            ("Show password", &hobel_icons::EYE)
        };
        let reveal = row()
            .key("reveal")
            .size(28.0, 24.0)
            .center()
            .radius(4.0)
            .hover_fill(theme.hover())
            .press_fill(theme.pressed)
            .focus_ring(2.0, -1.0, theme.focus())
            .cursor(Cursor::Pointer)
            .child(
                icon(glyph, 16.0)
                    .color(theme.secondary_text())
                    .a11y_hidden(),
            );
        TextBox::build(
            TextInput::new(edit)
                .width(None)
                .password_reveal(binding.key(), label, reveal, lens),
            theme,
            kit,
            Some(binding),
        )
    }
}

fn paint<'a>(theme: &'a FluentTheme, kit: &'a Kit) -> impl FnOnce(El, bool, bool) -> El + 'a {
    move |el, invalid, disabled| {
        let field = el.min_w(0.0).radius(4.0);
        if disabled {
            return field
                .fill(theme.disabled_fill)
                .border(1.0, theme.field_stroke)
                .opacity(0.65);
        }
        let field = field
            .fill(theme.field_fill)
            .hover_fill(theme.surface())
            .focus_within_flat();
        if theme.forced_colors() {
            let field =
                field
                    .border(1.0, theme.field_stroke)
                    .focus_within_ring(2.0, 0.0, theme.focus());
            return if invalid {
                field.border_dash(3.0, 2.0)
            } else {
                field
            };
        }
        let stroke = if invalid {
            kit.c.danger.fg
        } else {
            theme.field_stroke
        };
        let focus = if invalid { stroke } else { theme.accent() };
        field.border(1.0, stroke).focus_within_underline(2.0, focus)
    }
}
