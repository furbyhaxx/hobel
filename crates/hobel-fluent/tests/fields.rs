//! Exercise field semantics through the same editors used by the gallery.

use hobel::{Cx, El, Env, Ime, Key, KeyEvent, Mods, Runtime, col, text};
use hobel_fluent::{
    Field, FieldValidation, FluentTheme, InfoLabel, PasswordBox, SpinButton, TextArea, TextBox,
};
use hobel_kit::{NumberField, NumberFieldState, TextArea as AreaInput, TextInput};

struct Form {
    name: hobel::TextEdit,
    secret: hobel::TextEdit,
    notes: hobel::TextEdit,
    copies: NumberFieldState,
    info: bool,
}

fn form_view(s: &Form, cx: &mut Cx<Form>) -> El {
    let theme = FluentTheme::for_window(cx);
    let kit = theme.kit(cx.system_dark());
    let mut layer = Vec::new();
    let mut name = Field::new("name", "Project name")
        .required(true)
        .helper("Printed on the cover.");
    if s.name.text.is_empty() {
        name = name.validation(FieldValidation::Error("Enter a project name.".into()));
    }
    let name = name.build_with_label(
        &theme,
        &kit,
        |label| {
            InfoLabel::new(
                "name-info",
                label,
                "About the project name",
                text("Use a short name."),
            )
            .build(&theme, &kit, &mut layer, s.info, |s: &mut Form, open, _| {
                s.info = open
            })
        },
        |binding| {
            TextBox::build(
                TextInput::new(&s.name)
                    .width(None)
                    .on_edit(|s: &mut Form| &mut s.name),
                &theme,
                &kit,
                Some(binding),
            )
        },
    );
    col()
        .w_full()
        .max_w(240.0)
        .gap(8.0)
        .child(name)
        .child(
            Field::new("secret", "Passphrase").build(&theme, &kit, |binding| {
                PasswordBox::build(&s.secret, binding, &theme, &kit, |s: &mut Form| {
                    &mut s.secret
                })
            }),
        )
        .child(
            Field::new("copies", "Copies").build(&theme, &kit, |binding| {
                SpinButton::build(
                    NumberField::new(&s.copies)
                        .range(1.0..=5.0)
                        .step(2.0)
                        .integer()
                        .width(None)
                        .on_edit(|s: &mut Form| &mut s.copies),
                    &theme,
                    &kit,
                    Some(binding),
                )
            }),
        )
        .child(Field::new("notes", "Notes").build(&theme, &kit, |binding| {
            TextArea::build(
                AreaInput::new(&s.notes)
                    .width(None)
                    .auto_grow(2, 3)
                    .on_edit(|s: &mut Form| &mut s.notes),
                &theme,
                &kit,
                Some(binding),
            )
        }))
        .children(layer)
}

fn runtime() -> Runtime<Form> {
    let mut rt = Runtime::new(
        Form {
            name: hobel::TextEdit::default(),
            secret: hobel::TextEdit::default().secure(),
            notes: hobel::TextEdit::default(),
            copies: NumberFieldState::empty(),
            info: false,
        },
        form_view,
        (380.0, 500.0),
        Env::default(),
    );
    rt.frame(0.0);
    rt
}

fn key(rt: &mut Runtime<Form>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.016);
}

fn click(rt: &mut Runtime<Form>, key: &str) {
    let [x, y, w, h] = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect;
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    rt.pointer_down(x + w / 2.0, y + h / 2.0);
    rt.pointer_up(x + w / 2.0, y + h / 2.0);
    rt.frame(0.016);
}

fn focused(rt: &Runtime<Form>, key: &str) -> bool {
    rt.elements()
        .iter()
        .any(|e| e.focused && e.key.as_deref() == Some(key))
}

#[test]
fn field_names_describes_and_marks_the_editor_and_info_dismisses() {
    let mut rt = runtime();
    let tree = rt.accessibility_tree();
    let (_, name) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("name"))
        .unwrap();
    assert_eq!(name.label(), Some("Project name"));
    assert_eq!(
        name.description(),
        Some("Printed on the cover. Enter a project name.")
    );
    assert_eq!(name.invalid(), Some(hobel::accesskit::Invalid::True));
    assert!(name.is_required());
    click(&mut rt, "name-info-button");
    assert!(rt.state.info);
    key(&mut rt, Key::Escape);
    assert!(!rt.state.info);

    click(&mut rt, "name");
    rt.ime(Ime::Preedit("川".into(), Some((3, 3)), vec![]));
    rt.ime(Ime::Commit("川".into()));
    rt.frame(0.016);
    assert_eq!(rt.state.name.text, "川");
    let tree = rt.accessibility_tree();
    let (_, name) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("name"))
        .unwrap();
    assert_eq!(name.description(), Some("Printed on the cover."));
    assert_eq!(name.invalid(), None);
}

#[test]
fn revealing_a_pasted_password_returns_focus_and_keeps_the_tree_redacted() {
    let mut rt = runtime();
    click(&mut rt, "secret");
    rt.paste("violet-sample");
    rt.frame(0.016);
    assert_eq!(rt.state.secret.text, "violet-sample");
    assert!(rt.state.secret.is_secure());

    key(&mut rt, Key::Tab);
    assert!(focused(&rt, "reveal"));
    key(&mut rt, Key::Enter);
    assert!(focused(&rt, "secret"));
    assert!(rt.state.secret.is_revealed());
    let tree = rt.accessibility_tree();
    let (_, secret) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("secret"))
        .unwrap();
    assert_eq!(secret.label(), Some("Passphrase"));
    assert!(secret.value().is_none_or(str::is_empty));
    assert!(!format!("{tree:?}").contains("violet-sample"));

    click(&mut rt, "reveal");
    assert!(!rt.state.secret.is_revealed());
    assert!(focused(&rt, "secret"));
    click(&mut rt, "reveal");
    assert!(rt.state.secret.is_revealed());
    key(&mut rt, Key::Tab);
    assert!(!rt.state.secret.is_revealed());
    assert!(!format!("{:?}", rt.accessibility_tree()).contains("violet-sample"));

    rt.window_focus(true);
    click(&mut rt, "reveal");
    assert!(rt.state.secret.is_revealed());
    rt.window_focus(false);
    rt.frame(0.016);
    assert!(!rt.state.secret.is_revealed());
}

#[test]
fn spinbutton_validates_empty_and_out_of_range_drafts_and_steps_with_keys_and_pointer() {
    let mut rt = runtime();
    click(&mut rt, "copies");
    assert_eq!(rt.state.copies.value(), None);
    key(&mut rt, Key::Text("bad".into()));
    assert!(rt.state.copies.is_invalid());
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.copies.text(), "");
    assert_eq!(rt.state.copies.value(), None);
    key(&mut rt, Key::Text("9".into()));
    assert!(rt.state.copies.is_invalid());
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.copies.value(), Some(5.0));

    click(&mut rt, "increment");
    assert_eq!(rt.state.copies.value(), Some(5.0));
    click(&mut rt, "decrement");
    assert_eq!(rt.state.copies.value(), Some(3.0));
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.copies.value(), Some(1.0));
    let tree = rt.accessibility_tree();
    let (_, spin) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("copies"))
        .unwrap();
    assert_eq!(spin.role(), hobel::accesskit::Role::SpinButton);
    assert_eq!(spin.numeric_value(), Some(1.0));
    assert_eq!(spin.numeric_value_step(), Some(2.0));
}

#[test]
fn multiline_editor_accepts_newlines_wraps_and_scrolls() {
    let mut rt = runtime();
    click(&mut rt, "notes");
    assert!(
        focused(&rt, "notes"),
        "{:#?}",
        rt.elements()
            .into_iter()
            .filter(|e| e.key.as_deref() == Some("notes"))
            .collect::<Vec<_>>()
    );
    key(&mut rt, Key::Text("One long line that is deliberately wider than the field keeps wrapping as we paste more words.".into()));
    assert!(
        rt.state.notes.text.starts_with("One long line"),
        "{:?}",
        rt.state.notes.text
    );
    key(&mut rt, Key::Enter);
    assert!(
        rt.state.notes.text.ends_with('\n'),
        "{:?}",
        rt.state.notes.text
    );
    rt.paste("second line\nthird line\nfourth line\nfifth line");
    rt.frame(0.016);
    assert!(
        rt.state.notes.text.contains("\nsecond line\nthird line"),
        "{:?}",
        rt.state.notes.text
    );
    for _ in 0..40 {
        rt.frame(0.016);
    }
    let elements = rt.elements();
    let notes = elements
        .iter()
        .find(|e| e.key.as_deref() == Some("notes"))
        .unwrap();
    assert!(notes.rect[3] > 100.0, "wrapped content: {notes:?}");
    assert!(
        (58.0..=61.0).contains(&notes.visible[3]),
        "three rows in the viewport: {notes:?}"
    );
    assert!(
        notes.scrolled[1] > 0.0,
        "scroll follows the caret: {notes:?}"
    );
}
