use hobel::{Cx, El, Env, Ime, Key, KeyEvent, Runtime, col, el};
use hobel_fluent::{
    Button, ChoiceOption, ChoiceValue, EditableChoice, EditableChoiceState, FluentTheme,
};

#[derive(Default)]
struct State {
    habitat: EditableChoiceState,
    query: EditableChoiceState,
    tags: EditableChoiceState,
    submitted: Vec<ChoiceValue>,
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let theme = FluentTheme::from_context(cx);
    let mut layer = Vec::new();
    let mut closed = ChoiceOption::new("closed", "Ridge");
    closed.disabled = true;
    let mut options = vec![
        closed,
        ChoiceOption::new("east", "Ridge"),
        ChoiceOption::new("west", "Ridge"),
    ];
    options.extend((0..30).map(|i| ChoiceOption::new(format!("route-{i}"), format!("Route {i}"))));
    let combo = EditableChoice::combo_box("habitat", "Habitat", "Show habitats").build(
        &s.habitat,
        &options,
        &theme,
        |s: &mut State| &mut s.habitat,
        &mut layer,
    );
    let combo_query = EditableChoice::auto_suggest_box("query", "Guide query", "Submit query")
        .on_submit(|s: &mut State, value, _| s.submitted.push(value))
        .build(&s.query, &options, &theme, |s| &mut s.query, &mut layer);
    let tags = EditableChoice::tag_picker(
        "tags",
        "Tags",
        "Show tags",
        |tag| format!("Remove {}", tag.label()),
        "Backspace removes the last tag when the field is empty.",
    )
    .free_text(true)
    .build(
        &s.tags,
        &options,
        &theme,
        |s: &mut State| &mut s.tags,
        &mut layer,
    );
    col()
        .w_full()
        .h_full()
        .padding(12.0)
        .gap(12.0)
        .child(combo)
        .child(combo_query)
        .child(tags)
        .child(el().grow(1.0))
        .child(Button::new("outside", "Done").build(&theme, |_: &mut State, _| {}))
        .children(layer)
}

fn runtime() -> Runtime<State> {
    let mut runtime = Runtime::new(State::default(), view, (360.0, 430.0), Env::default());
    runtime.frame(0.0);
    runtime
}

fn click(runtime: &mut Runtime<State>, key: &str) {
    let [x, y, w, h] = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect;
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    runtime.frame(0.016);
}

fn key(runtime: &mut Runtime<State>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Default::default(),
    });
    runtime.frame(0.016);
}

fn type_text(runtime: &mut Runtime<State>, text: &str) {
    key(runtime, Key::Text(text.into()));
}

fn select_all(runtime: &mut Runtime<State>) {
    runtime.key(KeyEvent {
        key: Key::Command('a'),
        mods: hobel::Mods {
            cmd: true,
            ..Default::default()
        },
    });
    runtime.frame(0.016);
}

#[test]
fn combobox_commits_stable_ids_and_restores_its_value_after_escape_or_blur() {
    let mut app = runtime();
    click(&mut app, "habitat-action");
    type_text(&mut app, "rdg");
    click(&mut app, "habitat-option-closed");
    assert!(app.state.habitat.value().is_none());
    key(&mut app, Key::Down);
    key(&mut app, Key::Enter);
    assert_eq!(
        app.state.habitat.value().and_then(ChoiceValue::id),
        Some("west")
    );
    assert_eq!(app.state.habitat.draft().text, "Ridge");

    select_all(&mut app);
    type_text(&mut app, "zzzz");
    assert!(
        app.elements()
            .iter()
            .any(|el| el.text.as_deref() == Some("No matching options"))
    );
    key(&mut app, Key::Enter);
    assert_eq!(
        app.state.habitat.value().and_then(ChoiceValue::id),
        Some("west")
    );
    key(&mut app, Key::Escape);
    assert_eq!(app.state.habitat.draft().text, "Ridge");

    select_all(&mut app);
    type_text(&mut app, "rdg");
    click(&mut app, "habitat-option-east");
    assert_eq!(
        app.state.habitat.value().and_then(ChoiceValue::id),
        Some("east")
    );

    select_all(&mut app);
    type_text(&mut app, "route");
    click(&mut app, "outside");
    assert_eq!(app.state.habitat.draft().text, "Ridge");
    assert!(
        app.elements()
            .iter()
            .all(|el| el.exiting || el.key.as_deref() != Some("habitat-choices"))
    );
    click(&mut app, "habitat");
    key(&mut app, Key::Tab);
    assert!(
        app.elements()
            .iter()
            .any(|el| el.focused && el.key.as_deref() == Some("query"))
    );
}

#[test]
fn listbox_exposes_the_active_option_and_reveals_virtual_rows() {
    let mut app = runtime();
    click(&mut app, "habitat");
    type_text(&mut app, "rou");
    for _ in 0..5 {
        key(&mut app, Key::PageDown);
    }
    let tree = app.accessibility_tree();
    let (_, field) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Habitat") && node.active_descendant().is_some())
        .unwrap();
    let (list_id, _) = tree
        .nodes
        .iter()
        .find(|(_, node)| {
            node.label() == Some("Habitat") && node.role() == hobel::accesskit::Role::ListBox
        })
        .unwrap();
    assert!(field.controls().contains(list_id));
    let option = field.active_descendant().unwrap();
    let (_, option) = tree.nodes.iter().find(|(id, _)| *id == option).unwrap();
    assert_eq!(option.label(), Some("Route 25"));
    key(&mut app, Key::Enter);
    assert_eq!(
        app.state.habitat.value().and_then(ChoiceValue::id),
        Some("route-25")
    );
}

#[test]
fn auto_suggest_submits_only_after_ime_composition_and_supports_free_text() {
    let mut app = runtime();
    click(&mut app, "query");
    app.ime(Ime::Preedit("Ridge".into(), Some((5, 5)), vec![]));
    app.frame(0.016);
    key(&mut app, Key::Enter);
    assert!(app.state.submitted.is_empty());
    app.ime(Ime::Commit("Ridge".into()));
    app.frame(0.016);
    key(&mut app, Key::Enter);
    assert_eq!(app.state.submitted[0].id(), Some("east"));
    select_all(&mut app);
    type_text(&mut app, "  pond life  ");
    click(&mut app, "query-action");
    assert_eq!(
        app.state.submitted[1],
        ChoiceValue::Text("pond life".into())
    );
}

#[test]
fn tag_picker_excludes_chosen_ids_and_supports_pointer_and_backspace_removal() {
    let mut app = runtime();
    click(&mut app, "tags");
    type_text(&mut app, "rdg");
    key(&mut app, Key::Enter);
    assert_eq!(app.state.tags.tags()[0].id(), Some("east"));
    type_text(&mut app, "rdg");
    assert!(
        app.elements()
            .iter()
            .all(|el| el.key.as_deref() != Some("tags-option-east"))
    );
    click(&mut app, "tags-option-west");
    type_text(&mut app, "birds");
    key(&mut app, Key::Enter);
    assert_eq!(app.state.tags.tags().len(), 3);
    type_text(&mut app, "x");
    key(&mut app, Key::Backspace);
    assert_eq!(app.state.tags.draft().text, "");
    assert_eq!(app.state.tags.tags().len(), 3);
    key(&mut app, Key::Backspace);
    assert_eq!(app.state.tags.tags().len(), 2);
    click(&mut app, "tags-tag-option-east-remove");
    assert_eq!(app.state.tags.tags()[0].id(), Some("west"));
    assert!(
        app.elements()
            .iter()
            .any(|el| el.key.as_deref() == Some("tags") && el.focused)
    );
    key(&mut app, Key::Backspace);
    assert!(app.state.tags.tags().is_empty());
}
