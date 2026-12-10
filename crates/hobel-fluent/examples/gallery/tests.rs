use super::*;
use hobel::{ChromeInsets, Env, Key, KeyEvent, Runtime};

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
    app.ime(hobel::Ime::Preedit("riv".into(), Some((3, 3)), vec![]));
    app.frame(0.016);
    assert!(app.state.query.preedit().is_some() && app.state.query.text.is_empty());
    app.ime(hobel::Ime::Commit("e".into()));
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
    click(&mut app, "path-overflow-button");
    for _ in 0..30 {
        app.frame(0.016);
    }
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

#[test]
fn catalog_menu_and_modal_perform_real_notebook_actions() {
    let mut app = gallery();
    click(&mut app, "components");
    click(&mut app, "exhibit-tab-3");
    for _ in 0..45 {
        app.frame(0.016);
    }
    let [x, y, w, h] = rect(&app, "notebook-actions");
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    app.pointer_move(x, y);
    app.secondary_down(x, y);
    app.frame(0.016);
    app.secondary_up(x, y);
    app.frame(0.016);
    click(&mut app, "action-open");
    assert_eq!(app.state.page, Page::Notebook);
    click(&mut app, "components");
    click(&mut app, "confirm-create");
    assert!(
        app.elements()
            .iter()
            .any(|e| e.role == "dialog" && !e.exiting)
    );
    press(&mut app, Key::Escape);
    assert!(
        !app.elements()
            .iter()
            .any(|e| e.role == "dialog" && !e.exiting)
    );
    click(&mut app, "confirm-create");
    click(&mut app, "accept-create");
    assert_eq!(app.state.page, Page::Note(4));
    press(&mut app, Key::Text("From the dialog".into()));
    assert_eq!(app.state.notes[4].name(), "From the dialog");
}

#[test]
fn catalog_calendar_and_icon_search_are_interactive() {
    let mut app = gallery();
    click(&mut app, "components");
    click(&mut app, "exhibit-tab-2");
    assert!(app.elements().iter().any(|e| e.role == "tree"));
    let leaf = "Field guide/Habitats/Riverbank";
    click(&mut app, leaf);
    assert!(
        app.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some(leaf))
    );
    click(&mut app, "outing-date-picker");
    click(&mut app, "outing-date-calendar-day-2026-12-21");
    assert!(
        !app.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("outing-date-popover") && !e.exiting)
    );
    click(&mut app, "outing-date-picker");
    assert!(app.elements().iter().any(|e| e.key.as_deref()
        == Some("outing-date-calendar-day-2026-12-21")
        && e.item_selected
        && !e.exiting));
    press(&mut app, Key::Escape);
    click(&mut app, "exhibit-tab-5");
    click(&mut app, "icons-next");
    assert!(app.elements().iter().any(|e| {
        e.text
            .as_deref()
            .is_some_and(|t| t.starts_with("13–24 of "))
    }));
    click(&mut app, "face-Filled");
    click(&mut app, "icon-search");
    press(&mut app, Key::Text("leaf".into()));
    assert!(
        app.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("leaf_20")
                || e.text.as_deref().is_some_and(|t| t.starts_with("leaf_")))
    );
    press(&mut app, Key::Text("zzzz".into()));
    assert!(
        app.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("No matching icons"))
    );
}

#[test]
fn choosing_units_and_fuzzy_note_search_use_the_live_controls() {
    let mut app = gallery();
    click(&mut app, "components");
    click(&mut app, "exhibit-tab-1");
    let [x, y, w, h] = rect(&app, "include-archived");
    app.pointer_move(x + w / 2.0, y + h / 2.0);
    assert_eq!(app.cursor(), hobel::Cursor::Pointer);
    click(&mut app, "progress-format-trigger");
    click(&mut app, "option1");
    assert!(
        app.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("8 of 20 steps"))
    );
    click(&mut app, "exhibit-tab-2");
    for _ in 0..45 {
        app.frame(0.016);
    }
    click(&mut app, "jump-note-value-trigger");
    for _ in 0..45 {
        app.frame(0.016);
    }
    assert!(
        app.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("jump-note-content") && !e.exiting),
        "popup closed: {:?}",
        rect(&app, "jump-note-trigger")
    );
    press(&mut app, Key::Text("rvwlk".into()));
    for _ in 0..3 {
        app.frame(0.016);
    }
    assert!(
        app.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("jump-note-option-0") && !e.exiting)
    );
    press(&mut app, Key::Enter);
    assert_eq!(app.state.page, Page::Note(0));
}

#[test]
fn gallery_tabs_keep_selection_and_focus_after_switching_to_vertical() {
    let mut app = gallery();
    click(&mut app, "components");
    click(&mut app, "exhibit-tab-0");
    press(&mut app, Key::Right);
    assert!(app.state.catalog.exhibit == catalog::Exhibit::Inputs);
    assert!(
        app.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("exhibit-panel-1") && e.role == "tabpanel")
    );
    app.set_viewport((620.0, 760.0), 1.0);
    app.frame(0.016);
    assert!(
        app.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("exhibit-tab-1") && e.focused)
    );
    press(&mut app, Key::Down);
    assert!(app.state.catalog.exhibit == catalog::Exhibit::Library);
    press(&mut app, Key::End);
    assert!(app.state.catalog.exhibit == catalog::Exhibit::Fields);
    press(&mut app, Key::Home);
    assert!(app.state.catalog.exhibit == catalog::Exhibit::Basics);
    press(&mut app, Key::Tab);
    assert!(app.elements().iter().all(|e| !e.focused || e.role != "tab"));
}

#[test]
fn workspace_pane_focus_survives_rail_transition_and_back() {
    let mut app = gallery();
    click(&mut app, "notebook");
    app.set_viewport((850.0, 750.0), 1.0);
    app.frame(0.016);
    assert!(
        app.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("notebook") && e.focused)
    );
    assert_eq!(app.state.section(), Page::Notebook);
    click(&mut app, "archive");
    click(&mut app, "back");
    assert_eq!(app.state.section(), Page::Notebook);
}

#[test]
fn breadcrumb_overflow_keeps_focus_on_dismiss_and_navigates_with_keys() {
    let mut app = gallery();
    click(&mut app, "notebook");
    click(&mut app, "note-0");
    assert!(
        app.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("parent-collection"))
    );
    app.set_viewport((360.0, 750.0), 1.0);
    app.frame(0.016);
    click(&mut app, "path-overflow-button");
    press(&mut app, Key::Escape);
    assert!(!app.state.breadcrumb.is_open());
    assert!(
        app.elements()
            .iter()
            .any(|e| e.focused && e.key.as_deref() == Some("path-overflow-button"))
    );
    press(&mut app, Key::Enter);
    for _ in 0..30 {
        app.frame(0.016);
    }
    press(&mut app, Key::Down);
    press(&mut app, Key::Enter);
    assert_eq!(app.state.page, Page::Notebook);
}
