use super::*;
use rune::{ChromeInsets, Env, Key, KeyEvent, Runtime};

fn gallery() -> Runtime<State> {
    let mut state = State::default();
    state.open(Page::Preferences);
    let mut app = Runtime::new(state, view, (1502.0, 950.0), Env::new(true, 1.0));
    let mut insets = ChromeInsets::default();
    insets.height = 48.0;
    insets.trailing = 138.0;
    app.set_chrome_insets(insets);
    app.frame(0.0);
    app
}
fn rect(app: &Runtime<State>, key: &str) -> [f32; 4] {
    app.elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}
fn click(app: &mut Runtime<State>, key: &str) {
    let [x, y, w, h] = rect(app, key);
    app.pointer_move(x + w / 2.0, y + h / 2.0);
    app.pointer_down(x + w / 2.0, y + h / 2.0);
    app.pointer_up(x + w / 2.0, y + h / 2.0);
    app.frame(0.016);
}
fn press(app: &mut Runtime<State>, key: Key) {
    app.key(KeyEvent {
        key,
        mods: Default::default(),
    });
    app.frame(0.016);
}
#[test]
fn typing_and_resizing_preserve_the_page_and_edit_focus() {
    let mut app = gallery();
    click(&mut app, "search");
    press(&mut app, Key::Text("riv".into()));
    assert_eq!(app.state.page, Page::Preferences);
    let field = rect(&app, "search-field");
    let popup = rect(&app, "search-popup");
    assert_eq!((field[0], field[2]), (511.0, 480.0));
    assert_eq!((popup[0], popup[2]), (field[0], field[2]));
    app.set_viewport((330.0, 640.0), 1.0);
    app.frame(0.016);
    assert!(rect(&app, "title")[2] > 40.0);
    press(&mut app, Key::Text("er".into()));
    assert_eq!(app.state.query.text, "river");
    assert_eq!(rect(&app, "search-popup")[2], rect(&app, "search-field")[2]);
    press(&mut app, Key::Enter);
    assert_eq!(app.state.page, Page::Note(0));
}
#[test]
fn suggestion_click_and_escape_keep_their_distinct_actions() {
    let mut app = gallery();
    click(&mut app, "search");
    press(&mut app, Key::Text("river".into()));
    click(&mut app, "compact");
    assert_eq!(app.state.page, Page::Preferences);
    assert!(matches!(app.state.suggestions, search::Suggestions::Closed));
    click(&mut app, "search");
    click(&mut app, "search-clear");
    press(&mut app, Key::Text("nonexistent".into()));
    assert!(
        app.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("No matching notes"))
    );
    press(&mut app, Key::Escape);
    assert!(app.state.query.text.is_empty());
    assert_eq!(app.state.page, Page::Preferences);
    press(&mut app, Key::Text("trail".into()));
    click(&mut app, "match-1");
    assert_eq!(app.state.page, Page::Note(1));
}
#[test]
fn preferences_update_the_controls_and_reset_to_defaults() {
    let mut app = gallery();
    click(&mut app, "session-trigger");
    assert!(!app.state.details.is_open());
    click(&mut app, "compact");
    assert!(app.state.compact);
    click(&mut app, "reset");
    assert!(!app.state.compact && app.state.word_count);
}

#[test]
fn suggestions_follow_committed_input_and_support_keyboard_navigation() {
    let mut app = gallery();
    click(&mut app, "search");
    app.ime(rune::Ime::Preedit("riv".into(), Some((3, 3)), vec![]));
    app.frame(0.016);
    assert!(app.state.query.preedit().is_some() && app.state.query.text.is_empty());
    app.ime(rune::Ime::Commit("e".into()));
    app.frame(0.016);
    press(&mut app, Key::Down);
    press(&mut app, Key::Up);
    press(&mut app, Key::Down);
    press(&mut app, Key::Enter);
    assert_eq!(app.state.page, Page::Note(1));
    click(&mut app, "search");
    press(&mut app, Key::Text("river".into()));
    click(&mut app, "search-clear");
    assert!(app.state.query.text.is_empty());
    press(&mut app, Key::Text("river".into()));
    press(&mut app, Key::Tab);
    assert!(matches!(app.state.suggestions, search::Suggestions::Closed));
    assert!(
        !app.elements()
            .iter()
            .any(|el| el.focused && el.key.as_deref() == Some("search"))
    );
    assert!(
        app.elements()
            .iter()
            .all(|el| el.exiting || el.key.as_deref() != Some("search-popup"))
    );
}

#[test]
fn compact_navigation_and_contextual_commands_work_from_the_window() {
    let mut app = gallery();
    app.set_viewport((330.0, 640.0), 1.0);
    app.frame(0.016);
    click(&mut app, "menu");
    click(&mut app, "notebook");
    assert_eq!(app.state.page, Page::Notebook);
    assert!(!app.state.menu.is_open());
    click(&mut app, "note-0");
    assert_eq!(app.state.section(), Page::Notebook);
    click(&mut app, "parent-collection");
    assert_eq!(app.state.page, Page::Notebook);
    click(&mut app, "add");
    press(&mut app, Key::Text("Ridge log".into()));
    assert_eq!(app.state.notes[4].name(), "Ridge log");
    click(&mut app, "archive-note");
    assert_eq!(app.state.page, Page::Archive);
    click(&mut app, "note-4");
    click(&mut app, "archive-note");
    assert_eq!(app.state.page, Page::Notebook);
    assert!(!app.state.notes[4].archived);
}
