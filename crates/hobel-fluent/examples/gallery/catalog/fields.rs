//! A form demonstrating Hobel Kit editing with Fluent labels, validation and chrome.

use hobel::{El, TextEdit, Tx, col, text};
use hobel_fluent::{
    Button, ButtonAppearance, Field, FieldValidation, FluentTheme, InfoLabel, NumberBox,
    PasswordBox, SpinButton, TextArea, TextBox,
};
use hobel_kit::{Kit, NumberField, NumberFieldState, TextArea as TextAreaInput, TextInput};

use super::{State, card};

pub(super) struct Fields {
    name: TextEdit,
    password: TextEdit,
    notes: TextEdit,
    group_size: NumberFieldState,
    copies: NumberFieldState,
    info: bool,
    submitted: bool,
}

impl Default for Fields {
    fn default() -> Self {
        Self {
            name: TextEdit::new("River Survey"),
            password: TextEdit::default().secure(),
            notes: TextEdit::default(),
            group_size: NumberFieldState::new(Some(2.0)),
            copies: NumberFieldState::empty(),
            info: false,
            submitted: false,
        }
    }
}

impl Fields {
    pub(super) fn dismiss(&mut self) {
        self.info = false;
        self.password.set_revealed(false);
    }
}

pub(super) fn view(s: &State, theme: &FluentTheme, k: &Kit, layer: &mut Vec<El>) -> El {
    let fields = &s.catalog.fields;
    let invalid_name = fields.name.text.trim().is_empty();
    let mut name = Field::new("workspace-name", "Workspace name")
        .required(true)
        .helper("Appears on cover pages and exported field notes.");
    if fields.submitted {
        name = name.validation(if invalid_name {
            FieldValidation::Error("Enter a workspace name.".into())
        } else {
            FieldValidation::Success("Workspace name is ready.".into())
        });
    }
    let name = name.build_with_label(
        theme,
        k,
        |label| {
            InfoLabel::new(
                "workspace-name-info",
                label,
                "About the workspace name",
                text("Use the name your survey team recognizes. You can change it at any time.")
                    .font(FluentTheme::BODY)
                    .color(theme.text())
                    .wrap(),
            )
            .build(theme, k, layer, fields.info, |s: &mut State, open, _| {
                s.catalog.fields.info = open
            })
        },
        |binding| {
            TextBox::build(
                TextInput::new(&fields.name)
                    .placeholder("Enter a name")
                    .width(None)
                    .on_edit(|s: &mut State| &mut s.catalog.fields.name)
                    .on_submit(check_name)
                    .on_change(|s: &mut State, _| s.catalog.fields.submitted = false),
                theme,
                k,
                Some(binding),
            )
        },
    );
    let password = Field::new("field-passphrase", "Export passphrase")
        .helper("Try a sample passphrase in this session.")
        .build(theme, k, |binding| {
            PasswordBox::build(&fields.password, binding, theme, k, |s: &mut State| {
                &mut s.catalog.fields.password
            })
        });
    let mut size = Field::new("field-team-size", "Team size")
        .required(true)
        .helper("Between 1 and 20 people.");
    if fields.group_size.is_invalid() {
        size = size.validation(FieldValidation::Error(
            "Enter a whole number from 1 to 20.".into(),
        ));
    }
    let size = size.build(theme, k, |binding| {
        SpinButton::build(
            NumberField::new(&fields.group_size)
                .range(1.0..=20.0)
                .integer()
                .allow_empty(false)
                .width(None)
                .on_edit(|s: &mut State| &mut s.catalog.fields.group_size),
            theme,
            k,
            Some(binding),
        )
    });
    let mut copies =
        Field::new("field-copies", "Extra copies").helper("Leave blank for the default.");
    if fields.copies.is_invalid() {
        copies = copies.validation(FieldValidation::Error(
            "Enter 0 to 8 or leave blank.".into(),
        ));
    }
    let copies = copies.build(theme, k, |binding| {
        NumberBox::build(
            NumberField::new(&fields.copies)
                .range(0.0..=8.0)
                .integer()
                .width(None)
                .stepper(true)
                .on_edit(|s: &mut State| &mut s.catalog.fields.copies),
            theme,
            k,
            Some(binding),
        )
    });
    let notes = Field::new("field-notes-text", "Export notes").build(theme, k, |binding| {
        TextArea::build(
            TextAreaInput::new(&fields.notes)
                .placeholder("Add a note for readers")
                .width(None)
                .auto_grow(3, 4)
                .scroll_bar(true)
                .on_edit(|s: &mut State| &mut s.catalog.fields.notes),
            theme,
            k,
            Some(binding),
        )
    });
    let check = Button::new("check-form", "Check name")
        .appearance(ButtonAppearance::Primary)
        .build(theme, check_name);
    card("Export details", theme).child(
        col()
            .w_full()
            .max_w(560.0)
            .gap(14.0)
            .child(name)
            .child(password)
            .child(size)
            .child(copies)
            .child(notes)
            .child(col().items_start().child(check)),
    )
}

fn check_name(s: &mut State, tx: &mut Tx) {
    let fields = &mut s.catalog.fields;
    fields.submitted = true;
    if fields.name.text.trim().is_empty() {
        tx.focus("workspace-name", true);
    }
}
