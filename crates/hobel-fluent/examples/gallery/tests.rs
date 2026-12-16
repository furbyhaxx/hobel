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
fn rect<S: 'static>(app: &Runtime<S>, key: &str) -> [f32; 4] {
    app.elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}
fn click<S: 'static>(app: &mut Runtime<S>, key: &str) {
    let [x, y, w, h] = rect(app, key);
    app.pointer_move(x + w / 2.0, y + h / 2.0);
    app.pointer_down(x + w / 2.0, y + h / 2.0);
    app.pointer_up(x + w / 2.0, y + h / 2.0);
    app.frame(0.016);
}
fn press<S: 'static>(app: &mut Runtime<S>, key: Key) {
    app.key(KeyEvent {
        key,
        mods: Default::default(),
    });
    app.frame(0.016);
}

fn forced_colors_fixture() -> hobel::SystemContrast {
    hobel::SystemContrast {
        window: Color::BLACK,
        text: Color::WHITE,
        highlight: Color::WHITE,
        highlight_text: Color::BLACK,
        disabled: Color::WHITE,
        button: Color::BLACK,
        button_text: Color::WHITE,
        link: Color::WHITE,
    }
}

#[test]
fn archive_presents_a_summary_and_opens_the_selected_grid_row() {
    let mut app = gallery();
    click(&mut app, "archive");
    assert_eq!(app.state.page, Page::Archive);
    for (key, role) in [("archive-summary", "table"), ("archive-grid", "grid")] {
        assert!(
            app.elements()
                .iter()
                .any(|el| { el.key.as_deref() == Some(key) && el.role == role })
        );
    }
    click(&mut app, "words");
    assert_eq!(
        app.state.archive_grid.sort(),
        Some(("words", hobel_kit::SortDir::Ascending))
    );
    click(&mut app, "words");
    assert_eq!(
        app.state.archive_grid.sort(),
        Some(("words", hobel_kit::SortDir::Descending))
    );
    click(&mut app, "note-3");
    assert_eq!(app.state.archive_grid.selected_len(), 1);
    let assert_selection = |app: &Runtime<State>, selected| {
        let tree = app.accessibility_tree();
        for key in ["note-3", "cell-6-note-3title", "cell-6-note-3words"] {
            let state = tree
                .nodes
                .iter()
                .find(|(_, node)| node.author_id() == Some(key))
                .and_then(|(_, node)| node.is_selected());
            assert_eq!(state, Some(selected), "{key}");
        }
    };
    assert_selection(&app, true);
    press(&mut app, Key::Escape);
    assert_eq!(app.state.archive_grid.selected_len(), 0);
    assert_selection(&app, false);
    assert_eq!(
        app.accessibility_tree()
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some("Selection cleared"))
            .count(),
        1
    );
    assert!(overlay_focus(&app, "archive-grid"));
    press(&mut app, Key::Right);
    assert!(
        app.accessibility_json()
            .to_string()
            .contains(r#""activeDescendant":"cell-6-note-3words""#)
    );
    press(&mut app, Key::Enter);
    assert_eq!(app.state.page, Page::Note(3));
}

#[test]
fn empty_archive_exposes_its_summary_and_skips_the_grid_in_tab_order() {
    let mut app = gallery();
    app.update(|state, _| {
        for note in &mut state.notes {
            note.archived = false;
        }
    });
    app.frame(0.016);
    click(&mut app, "archive");
    assert_eq!(app.state.page, Page::Archive);
    let tree = app.accessibility_json().to_string();
    assert!(tree.contains("Archive summary"));
    assert!(tree.contains("The archive is empty."));
    assert!(
        app.elements()
            .iter()
            .all(|el| { el.exiting || el.key.as_deref() != Some("archive-grid") })
    );
}

#[test]
fn archive_grid_reveals_the_active_cell_inside_its_narrow_viewport() {
    let mut app = Runtime::new(
        State::default(),
        |s, cx| {
            let theme = FluentTheme::for_window(cx);
            archive::view(s, &theme, cx.system_dark())
        },
        (230.0, 550.0),
        Env::new(true, 1.0),
    );
    app.frame(0.0);
    let [left, _, width, _] = rect(&app, "archive-grid");
    let cell = "cell-6-note-3words";
    let [x, _, w, _] = rect(&app, cell);
    assert!(x + w > left + width + 1.0);
    press(&mut app, Key::Tab);
    assert!(overlay_focus(&app, "archive-grid"));
    press(&mut app, Key::Right);
    press(&mut app, Key::Right);
    for _ in 0..30 {
        app.frame(0.016);
    }
    let [x, _, w, _] = rect(&app, cell);
    assert!(
        x >= left - 0.05 && x + w <= left + width + 0.05,
        "active cell [{x}, {}] should be visible inside [{left}, {}]",
        x + w,
        left + width
    );
}

#[test]
fn archive_grid_wraps_keyboard_navigation_in_rtl_without_extra_tab_stops() {
    let mut app = Runtime::new(
        State::default(),
        |s, cx| {
            let theme = FluentTheme::for_window(cx);
            col()
                .dir(hobel::Direction::Rtl)
                .w_full()
                .child(archive::view(s, &theme, cx.system_dark()))
                .child(
                    Button::new("after-archive", "Return to notebook")
                        .build(&theme, |_: &mut State, _| {}),
                )
        },
        (230.0, 550.0),
        Env::new(true, 1.0),
    );
    app.frame(0.0);
    press(&mut app, Key::Tab);
    assert!(overlay_focus(&app, "archive-grid"));
    press(&mut app, Key::Left);
    assert!(
        app.accessibility_json()
            .to_string()
            .contains(r#""activeDescendant":"cell-6-note-3title""#)
    );
    press(&mut app, Key::Left);
    assert!(
        app.accessibility_json()
            .to_string()
            .contains(r#""activeDescendant":"cell-6-note-3words""#)
    );
    press(&mut app, Key::Tab);
    assert!(overlay_focus(&app, "after-archive"));
}

#[test]
fn split_button_dispatches_the_primary_or_menu_action_once() {
    use hobel_fluent::{Command, CommandSet, MenuButton, SplitButton};

    struct Counter {
        primary: usize,
        alternate: usize,
        open: bool,
        primary_disabled: bool,
        menu_disabled: bool,
        commands: CommandSet<Counter>,
    }

    let commands = CommandSet::new([Command::new(
        "alternate",
        "Alternate",
        |s: &mut Counter, _| {
            s.alternate += 1;
        },
    )]);
    let mut app = Runtime::new(
        Counter {
            primary: 0,
            alternate: 0,
            open: false,
            primary_disabled: false,
            menu_disabled: false,
            commands,
        },
        |s, cx| {
            let theme = FluentTheme::for_window(cx);
            let mut layer = Vec::new();
            let split = SplitButton::new(
                Button::new("primary", "Primary").disabled(s.primary_disabled),
                MenuButton::new(
                    "alternate-actions",
                    "More actions",
                    &s.commands,
                    &["alternate"],
                )
                .open(s.open)
                .disabled(s.menu_disabled),
            )
            .build(
                s,
                cx,
                &theme,
                &mut layer,
                |s, _| s.primary += 1,
                |s, open, _| s.open = open,
            );
            col().child(split).children(layer)
        },
        (500.0, 300.0),
        Env::new(true, 1.0),
    );
    app.frame(0.0);
    let check_accessible_actions = |app: &Runtime<Counter>, expanded| {
        let tree = app.accessibility_tree();
        let primary = tree
            .nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some("primary"));
        let menu = tree
            .nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some("alternate-actions-button"))
            .unwrap();
        if expanded {
            assert!(primary.is_none(), "the open menu masks the primary action");
        } else {
            let primary = primary.expect("the closed split exposes its primary action");
            assert_ne!(primary.0, menu.0);
            assert_eq!(primary.1.label(), Some("Primary"));
        }
        assert_eq!(menu.1.label(), Some("More actions"));
        assert_eq!(menu.1.is_expanded(), Some(expanded));
    };
    check_accessible_actions(&app, false);
    click(&mut app, "primary");
    assert_eq!(app.state.primary, 1);
    click(&mut app, "alternate-actions-button");
    assert!(app.state.open);
    check_accessible_actions(&app, true);
    press(&mut app, Key::Escape);
    assert!(!app.state.open);
    check_accessible_actions(&app, false);
    assert!(
        app.elements()
            .iter()
            .any(|el| { el.key.as_deref() == Some("alternate-actions-button") && el.focused })
    );
    press(&mut app, Key::Enter);
    assert!(app.state.open);
    click(&mut app, "alternate-actions-command-alternate");
    assert_eq!((app.state.primary, app.state.alternate), (1, 1));
    assert!(!app.state.open);
    app.update(|s, _| s.primary_disabled = true);
    app.frame(0.016);
    click(&mut app, "primary");
    assert_eq!(app.state.primary, 1);
    click(&mut app, "alternate-actions-button");
    assert!(app.state.open);
    app.pointer_down(490.0, 290.0);
    app.pointer_up(490.0, 290.0);
    app.frame(0.016);
    assert!(!app.state.open);
    app.update(|s, _| {
        s.primary_disabled = false;
        s.menu_disabled = true;
    });
    app.frame(0.016);
    click(&mut app, "alternate-actions-button");
    assert!(!app.state.open);
    click(&mut app, "primary");
    assert_eq!(app.state.primary, 2);
}

#[test]
fn compound_button_wraps_with_one_accessible_label_and_description() {
    use hobel_fluent::CompoundButton;

    const LABEL: &str = "Export the selected field notes";
    const SUPPORT: &str = "Include archived notebooks, draft observations and attached references.";

    let contrast = forced_colors_fixture();
    for (dark, colors) in [(false, None), (true, None), (true, Some(contrast))] {
        let mut app = Runtime::new(
            0usize,
            |_, cx| {
                col().child(
                    CompoundButton::new(Button::new("compound", LABEL), SUPPORT)
                        .build(&FluentTheme::for_window(cx), |count: &mut usize, _| {
                            *count += 1
                        })
                        .w_full(),
                )
            },
            (240.0, 400.0),
            Env::new(dark, 1.0),
        );
        app.set_system_contrast(colors);
        app.frame(0.0);
        let normal_height = rect(&app, "compound")[3];
        app.set_system_text_scale(2.0);
        for _ in 0..30 {
            app.frame(0.016);
        }
        let [_, _, width, height] = rect(&app, "compound");
        assert!(
            width <= 240.05 && height > normal_height,
            "compound button at 200%: {width} × {height}, original height {normal_height}"
        );
        let tree = app.accessibility_json().to_string();
        assert!(tree.contains(&format!(r#""name":"{LABEL}""#)));
        assert!(tree.contains(&format!(r#""description":"{SUPPORT}""#)));
        assert_eq!(tree.matches(LABEL).count(), 1);
        assert_eq!(tree.matches(SUPPORT).count(), 1);
        press(&mut app, Key::Tab);
        press(&mut app, Key::Enter);
        assert_eq!(app.state, 1);
    }
}

#[test]
fn tag_group_keyboard_removal_moves_to_the_next_tag_then_the_fallback() {
    use hobel_fluent::{Tag, TagGroup};

    const LABEL: &str = "Ridge observations from the northern trail";
    struct Filters([bool; 2], bool);
    let mut app = Runtime::new(
        Filters([true, true], false),
        |s, cx| {
            let theme = FluentTheme::for_window(cx);
            let order = if s.1 { [1, 0] } else { [0, 1] };
            let tags = order
                .into_iter()
                .filter(|&i| s.0[i])
                .map(|i| {
                    Tag::new(format!("filter-{i}"), LABEL).dismissible(
                        format!("Remove {LABEL} {i}"),
                        Some(format!("Removed ridge {i}")),
                        move |s: &mut Filters, _| s.0[i] = false,
                    )
                })
                .collect();
            col()
                .child(
                    TagGroup::new("filters", "Filters")
                        .focus_fallback("fallback")
                        .build(tags, &theme),
                )
                .child(
                    Button::new("fallback", "Reset")
                        .build(&theme, |s: &mut Filters, _| s.0 = [true; 2]),
                )
        },
        (400.0, 240.0),
        Env::new(true, 1.0),
    );
    app.frame(0.0);
    press(&mut app, Key::Tab);
    assert!(
        app.elements()
            .iter()
            .any(|el| el.key.as_deref() == Some("filter-0-remove") && el.focused)
    );
    press(&mut app, Key::Delete);
    assert_eq!(app.state.0, [false, true]);
    assert!(app.accessibility_tree().nodes.iter().any(|(_, node)| {
        node.label() == Some("Removed ridge 0")
            && node.live() == Some(hobel::accesskit::Live::Polite)
    }));
    assert!(
        app.elements()
            .iter()
            .any(|el| el.key.as_deref() == Some("filter-1-remove") && el.focused)
    );
    press(&mut app, Key::Backspace);
    assert_eq!(app.state.0, [false, false]);
    assert!(
        app.elements()
            .iter()
            .any(|el| el.key.as_deref() == Some("fallback") && el.focused)
    );
    press(&mut app, Key::Enter);
    app.update(|_, tx| tx.focus("filter-0-remove", true));
    app.frame(0.016);
    let focused_node_id = |app: &Runtime<Filters>| {
        let tree = app.accessibility_tree();
        let (id, node) = tree.nodes.iter().find(|(id, _)| *id == tree.focus).unwrap();
        assert_eq!(node.author_id(), Some("filter-0-remove"));
        assert_eq!(node.label(), Some(format!("Remove {LABEL} 0").as_str()));
        *id
    };
    let id = focused_node_id(&app);
    app.update(|s, _| s.1 = true);
    app.frame(0.016);
    assert_eq!(focused_node_id(&app), id);
    click(&mut app, "filter-0-remove");
    assert_eq!(app.state.0, [false, true]);
    assert!(overlay_focus(&app, "filter-1-remove"));
}
#[test]
fn tag_group_wraps_in_rtl_at_large_text_and_skips_disabled_tags() {
    use hobel_fluent::{Tag, TagGroup};

    let mut app = Runtime::new(
        (),
        |_, cx| {
            let theme = FluentTheme::for_window(cx);
            let tags = (0..6)
                .map(|index| {
                    Tag::new(format!("topic-{index}"), "Ridge")
                        .dismissible(format!("Remove ridge {index}"), None, |_: &mut (), _| {})
                        .disabled(index == 1)
                })
                .collect();
            col()
                .dir(hobel::Direction::Rtl)
                .w_full()
                .child(TagGroup::new("topics", "Topics").build(tags, &theme))
        },
        (320.0, 300.0),
        Env::new(true, 1.0),
    );
    app.set_system_text_scale(2.0);
    app.frame(0.0);
    let [first_x, first_y, ..] = rect(&app, "topic-0");
    let [second_x, second_y, ..] = rect(&app, "topic-1");
    let [_, last_y, ..] = rect(&app, "topic-5");
    assert!((first_y - second_y).abs() < 0.05 && second_x < first_x);
    assert!(last_y > first_y, "tags should wrap inside the group");
    press(&mut app, Key::Tab);
    assert!(overlay_focus(&app, "topic-0-remove"));
    press(&mut app, Key::Tab);
    assert!(overlay_focus(&app, "topic-2-remove"));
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
    app.key(KeyEvent {
        key: Key::Left,
        mods: hobel::Mods {
            shift: true,
            ..Default::default()
        },
    });
    app.frame(0.016);
    assert_eq!((app.state.query.anchor, app.state.query.focus), (3, 2));
    app.set_viewport((330.0, 640.0), 1.0);
    app.frame(0.016);
    assert!(rect(&app, "title")[2] > 40.0);
    assert_eq!((app.state.query.anchor, app.state.query.focus), (3, 2));
    press(&mut app, Key::Text("ver".into()));
    assert_eq!(app.state.query.text, "river");
    assert_eq!(rect(&app, "search-popup")[2], rect(&app, "search-field")[2]);
    press(&mut app, Key::Down);
    let tree = app.accessibility_tree();
    let (_, input) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("search"))
        .unwrap();
    assert_eq!(input.is_expanded(), Some(true));
    let (_, active) = tree
        .nodes
        .iter()
        .find(|(id, _)| Some(*id) == input.active_descendant())
        .unwrap();
    assert_eq!(active.author_id(), Some("search-match-0"));
    press(&mut app, Key::Enter);
    assert_eq!(app.state.page, Page::Note(0));
}

#[test]
fn titlebar_search_moves_below_caption_band_at_large_text_without_remounting() {
    let mut app = gallery();
    click(&mut app, "search");
    press(&mut app, Key::Text("riv".into()));
    app.set_system_text_scale(2.0);
    for _ in 0..30 {
        app.frame(0.016);
    }
    let [_, top, _, height] = rect(&app, "search-field");
    let [_, band_top, _, band_height] = rect(&app, "band");
    assert!(
        top + 0.05 >= band_top + band_height,
        "search field top {top}, caption band ends at {}",
        band_top + band_height
    );
    assert_eq!(height, 68.0);
    assert!(overlay_focus(&app, "search"));
    press(&mut app, Key::Text("er".into()));
    assert_eq!(app.state.query.text, "river");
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
    assert_eq!(app.state.query.text, "nonexistent");
    assert!(matches!(app.state.suggestions, search::Suggestions::Closed));
    press(&mut app, Key::Escape);
    assert!(app.state.query.text.is_empty());
    assert_eq!(app.state.page, Page::Preferences);
    press(&mut app, Key::Text("trail".into()));
    click(&mut app, "search-match-1");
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
    press(&mut app, Key::Enter);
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
    assert!(app.state.catalog.exhibit == catalog::Exhibit::Media);
    press(&mut app, Key::Up);
    assert!(app.state.catalog.exhibit == catalog::Exhibit::Notifications);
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

fn overlay_gallery() -> Runtime<State> {
    let mut app = gallery();
    app.update(|s, _| {
        s.open(Page::Components);
        s.catalog.exhibit = catalog::Exhibit::Commands;
        s.catalog.open_overlay_exhibit();
    });
    app.frame(0.016);
    app
}

fn shown(app: &Runtime<State>, key: &str) -> bool {
    app.elements()
        .iter()
        .any(|e| !e.exiting && e.key.as_deref() == Some(key))
}

fn overlay_focus<S: 'static>(app: &Runtime<S>, key: &str) -> bool {
    app.elements()
        .iter()
        .any(|e| e.focused && e.key.as_deref() == Some(key))
}

#[test]
fn scoped_popover_stays_mounted_when_its_accent_changes() {
    let mut app = overlay_gallery();
    app.set_viewport((1502.0, 1100.0), 1.0);
    app.frame(0.016);
    let fill = |app: &Runtime<State>, key: &str| {
        app.elements()
            .iter()
            .find(|element| !element.exiting && element.key.as_deref() == Some(key))
            .unwrap()
            .fill
    };
    let before = fill(&app, "scope-open");
    click(&mut app, "scope-open");
    assert!(shown(&app, "scope-preview-content"));
    let bounds = rect(&app, "scope-preview-content");
    assert_eq!(fill(&app, "scope-change-accent"), before);
    click(&mut app, "scope-change-accent");
    app.pointer_move(1.0, 1.0);
    for _ in 0..30 {
        app.frame(0.016);
    }
    assert!(shown(&app, "scope-preview-content"));
    assert_eq!(rect(&app, "scope-preview-content"), bounds);
    let after = fill(&app, "scope-change-accent");
    assert_ne!(after, before);
    assert_eq!(fill(&app, "scope-open"), after);
    press(&mut app, Key::Escape);
    assert!(!shown(&app, "scope-preview-content"));
    click(&mut app, "scope-open");
    assert_eq!(fill(&app, "scope-change-accent"), after);
    app.pointer_move(1.0, 1.0);
    let dark_canvas = fill(&app, "field-notes");
    app.set_system_dark(false);
    app.set_system_accent(hobel::SystemAccent::new(
        hobel::color::hex("#f2c400").unwrap(),
        hobel::Color::BLACK,
    ));
    for _ in 0..30 {
        app.frame(0.016);
    }
    assert!(shown(&app, "scope-preview-content"));
    assert_ne!(fill(&app, "field-notes"), dark_canvas);
    assert_eq!(fill(&app, "scope-open"), after);
    assert_eq!(fill(&app, "scope-change-accent"), after);
    let contrast = forced_colors_fixture();
    app.set_system_contrast(Some(contrast));
    for _ in 0..30 {
        app.frame(0.016);
    }
    assert!(shown(&app, "scope-preview-content"));
    assert_eq!(fill(&app, "scope-change-accent"), contrast.highlight);
    app.set_system_contrast(None);
    for _ in 0..30 {
        app.frame(0.016);
    }
    assert!(shown(&app, "scope-preview-content"));
    assert_eq!(fill(&app, "scope-change-accent"), after);
}

#[test]
fn in_content_search_at_large_text_keeps_its_own_query_and_opens_a_note() {
    let mut app = gallery();
    app.update(|s, _| {
        s.open(Page::Components);
        s.catalog.exhibit = catalog::Exhibit::Editors;
        s.catalog.open_picker_exhibit();
    });
    app.set_viewport((390.0, 870.0), 1.0);
    app.set_system_text_scale(2.0);
    app.frame(0.016);
    app.update(|_, tx| {
        tx.instant();
        tx.scroll_into_view("guide-search-field");
    });
    for _ in 0..4 {
        app.frame(0.016);
    }
    assert_eq!(rect(&app, "guide-search-field")[3], 68.0);
    click(&mut app, "guide-search");
    assert!(overlay_focus(&app, "guide-search"));
    press(&mut app, Key::Text("river".into()));
    assert!(shown(&app, "guide-search-match-0"));
    assert!(rect(&app, "guide-search-match-0")[3] >= 120.0);
    assert!(app.state.query.text.is_empty());
    press(&mut app, Key::Down);
    press(&mut app, Key::Enter);
    assert_eq!(app.state.page, Page::Note(0));
}

#[test]
fn nested_flyouts_unwind_one_surface_at_a_time() {
    let mut app = overlay_gallery();
    click(&mut app, "export-flyout-open");
    click(&mut app, "export-formats-open");
    assert!(shown(&app, "export-flyout-content"));
    assert!(shown(&app, "export-formats-content"));
    press(&mut app, Key::Escape);
    assert!(!shown(&app, "export-formats-content"));
    assert!(shown(&app, "export-flyout-content"));
    assert!(overlay_focus(&app, "export-formats-open"));
    press(&mut app, Key::Escape);
    assert!(!shown(&app, "export-flyout-content"));
    assert!(overlay_focus(&app, "export-flyout-open"));

    click(&mut app, "export-flyout-open");
    click(&mut app, "export-formats-open");
    click(&mut app, "export-select-markdown");
    assert!(shown(&app, "export-flyout-content"));
    assert!(
        app.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Markdown without source references"))
    );
}

#[test]
fn reduced_motion_takes_effect_during_popover_animation_and_rapid_reopen() {
    let mut app = overlay_gallery();
    let opacity = |app: &Runtime<State>| {
        app.elements()
            .iter()
            .find(|el| !el.exiting && el.key.as_deref() == Some("export-details-content"))
            .unwrap()
            .opacity
    };
    app.update(|_, tx| tx.focus("export-details-open", true));
    press(&mut app, Key::Enter);
    assert!(opacity(&app) < 1.0);
    app.set_system_reduced_motion(true);
    app.frame(0.016);
    assert_eq!(opacity(&app), 1.0);
    assert!(overlay_focus(&app, "export-details-done"));
    press(&mut app, Key::Escape);
    assert!(overlay_focus(&app, "export-details-open"));
    assert!(
        app.elements()
            .iter()
            .all(|el| el.key.as_deref() != Some("export-details-content"))
    );
    press(&mut app, Key::Enter);
    assert_eq!(opacity(&app), 1.0);
    assert!(overlay_focus(&app, "export-details-done"));
}

#[test]
fn nonmodal_popover_and_teaching_tip_leave_the_target_usable() {
    let mut app = overlay_gallery();
    app.update(|_, tx| tx.focus("export-details-open", true));
    press(&mut app, Key::Enter);
    assert!(shown(&app, "export-details-content"));
    assert!(overlay_focus(&app, "export-details-done"));
    press(&mut app, Key::Escape);
    assert!(overlay_focus(&app, "export-details-open"));

    click(&mut app, "export-tip-open");
    assert!(shown(&app, "export-tip-content"));
    click(&mut app, "export-tip-dismiss");
    assert!(!shown(&app, "export-tip-content"));
    click(&mut app, "export-inline-open");
    assert!(shown(&app, "export-inline"));
}

#[test]
fn drawer_tab_scope_depends_on_modality_and_escape_restores_focus() {
    let mut app = overlay_gallery();
    click(&mut app, "export-drawer-open");
    for _ in 0..100 {
        app.frame(0.016);
    }
    for _ in 0..7 {
        press(&mut app, Key::Tab);
        let elements = app.elements();
        let focused = elements.iter().find(|e| e.focused).expect("modal focus");
        assert!(focused.path.contains("/export-drawer/"), "{}", focused.path);
    }
    press(&mut app, Key::Escape);
    assert!(!shown(&app, "export-drawer"));
    assert!(overlay_focus(&app, "export-drawer-open"));

    click(&mut app, "export-inline-open");
    app.update(|_, tx| tx.focus("export-references", true));
    let mut left = false;
    for _ in 0..7 {
        press(&mut app, Key::Tab);
        left |= app
            .elements()
            .iter()
            .any(|e| e.focused && !e.path.contains("/export-inline/"));
    }
    assert!(left);
    app.update(|_, tx| tx.focus("export-inline-close", true));
    press(&mut app, Key::Escape);
    assert!(!shown(&app, "export-inline"));
    assert!(overlay_focus(&app, "export-inline-open"));
}

#[test]
fn field_guide_checks_cascade_and_survive_collapse_with_selection_intact() {
    use hobel_fluent::TreeCheckState::{Checked, Mixed, Unchecked};

    let mut app = gallery();
    click(&mut app, "components");
    click(&mut app, "exhibit-tab-2");
    let tree = "files";
    let branch = "Field guide/Habitats";
    let child = "Field guide/Habitats/Riverbank";
    click(&mut app, branch);
    assert!(app.state.catalog.guide_is_selected(branch));
    assert!(shown(&app, child), "selecting a branch leaves it expanded");
    press(&mut app, Key::Text(" ".into()));
    assert_eq!(app.state.catalog.guide_check_state(child), Some(Checked));
    let row = app
        .elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some(child))
        .expect("child row");
    let checkbox_path = format!("{}/leading/checkbox", row.path);
    let checkbox = app
        .elements()
        .into_iter()
        .find(|el| el.path == checkbox_path)
        .expect("child checkbox");
    let [x, y, w, h] = checkbox.rect;
    app.pointer_move(x + w / 2.0, y + h / 2.0);
    app.pointer_down(x + w / 2.0, y + h / 2.0);
    app.pointer_up(x + w / 2.0, y + h / 2.0);
    app.frame(0.016);
    assert!(app.state.catalog.guide_is_selected(branch));
    assert_eq!(app.state.catalog.guide_check_state(child), Some(Unchecked));
    assert_eq!(app.state.catalog.guide_check_state(branch), Some(Mixed));

    press(&mut app, Key::Left);
    assert!(!shown(&app, child));
    press(&mut app, Key::Right);
    assert!(shown(&app, child));
    assert_eq!(app.state.catalog.guide_check_state(branch), Some(Mixed));
    assert!(overlay_focus(&app, tree));
    let access = app.accessibility_tree();
    assert!(access.nodes.iter().any(|(_, node)| {
        node.author_id() == Some(branch) && node.toggled() == Some(hobel::accesskit::Toggled::Mixed)
    }));
}

fn collections_gallery() -> Runtime<State> {
    let mut app = gallery();
    app.update(|s, _| {
        s.open(Page::Components);
        s.catalog.exhibit = catalog::Exhibit::Library;
        s.catalog.open_collections_exhibit();
    });
    app.frame(0.016);
    app
}

#[test]
fn outing_queue_reorders_within_and_across_groups_and_cancels() {
    use hobel_kit::sortable::item_key;
    let mut app = collections_gallery();
    app.update(|_, tx| tx.focus(item_key("outing-queue", "riverbank"), true));
    press(&mut app, Key::Text(" ".into()));
    press(&mut app, Key::Down);
    press(&mut app, Key::Enter);
    assert_eq!(
        &app.state.catalog.queue_order(0)[..2],
        ["ridge", "riverbank"]
    );

    app.update(|_, tx| tx.focus(item_key("outing-queue", "woodland"), true));
    press(&mut app, Key::Text(" ".into()));
    press(&mut app, Key::Down);
    press(&mut app, Key::Enter);
    assert!(!app.state.catalog.queue_order(0).contains(&"woodland"));
    assert!(app.state.catalog.queue_order(1).contains(&"woodland"));
    let previous = app.state.catalog.queue_order(1);
    press(&mut app, Key::Text(" ".into()));
    press(&mut app, Key::Down);
    press(&mut app, Key::Escape);
    assert_eq!(app.state.catalog.queue_order(1), previous);
}

#[test]
fn source_drop_rejects_mixed_batches_and_unavailable_operations() {
    use hobel::{DragOperation, DragOperations, Mods};
    let mut app = collections_gallery();
    let [x, y, w, h] = rect(&app, "source-drop");
    let at = Some((x + w / 2.0, y + h / 2.0));

    app.drop_files(vec!["ridge.md".into(), "unsupported.bin".into()], at);
    app.frame(0.016);
    assert!(app.state.catalog.imported_names().is_empty());

    app.drop_files_with(
        vec!["ridge.md".into()],
        at,
        Mods::default(),
        DragOperations::MOVE,
        Some(DragOperation::Move),
    );
    app.frame(0.016);
    assert!(app.state.catalog.imported_names().is_empty());

    app.drag_files(vec!["ridge.MD".into()], at);
    app.frame(0.016);
    assert!(app.state.catalog.source_hovering());

    app.drop_files(vec!["ridge.MD".into()], at);
    app.frame(0.016);
    assert_eq!(app.state.catalog.imported_names(), &["ridge.MD"]);
    assert!(shown(&app, "ridge.MD"));
}

fn loading_gallery() -> Runtime<State> {
    let mut app = gallery();
    app.poll = Some(catalog::poll);
    app.update(|s, _| {
        s.open(Page::Components);
        s.catalog.exhibit = catalog::Exhibit::Media;
        s.catalog.open_loading_exhibit();
    });
    app.frame(0.016);
    app.settle_all();
    app.frame(0.016);
    app
}

fn focus_loading_command(app: &mut Runtime<State>, key: &'static str) {
    app.update(|_, tx| tx.focus(key, true));
    app.frame(0.016);
    press(app, Key::Enter);
}

fn advance_loading(app: &mut Runtime<State>, frames: usize) {
    for _ in 0..frames {
        app.frame(0.016);
    }
}

#[test]
fn route_summary_reports_progress_once_and_settles_at_the_same_geometry() {
    let mut app = loading_gallery();
    let before = rect(&app, "summary-result");
    focus_loading_command(&mut app, "route-summary-start");
    let tree = app.accessibility_tree();
    let (_, region) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("summary-result"))
        .expect("summary region");
    assert!(region.is_busy());
    assert_eq!(
        tree.nodes
            .iter()
            .filter(|(_, n)| n.label() == Some("Finding notes for the route summary"))
            .count(),
        1
    );
    let (_, ring) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("summary-progress"))
        .expect("spinner");
    assert_eq!(ring.numeric_value(), None);
    assert!(shown(&app, "summary-placeholder-block"));
    assert_eq!(rect(&app, "summary-result"), before);
    advance_loading(&mut app, 79);
    let tree = app.accessibility_tree();
    let (_, progress) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("summary-progress"))
        .expect("determinate progress");
    assert!(progress.numeric_value().is_some());
    assert!(overlay_focus(&app, "route-summary-start"));
    advance_loading(&mut app, 160);
    assert_eq!(rect(&app, "summary-result"), before);
    assert!(!shown(&app, "summary-placeholder-block"));
    assert!(overlay_focus(&app, "route-summary-start"));
    let tree = app.accessibility_tree();
    let (_, region) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("summary-result"))
        .expect("summary region");
    assert!(!region.is_busy());
    assert!(tree.nodes.iter().any(|(_, n)| {
        n.live() == Some(hobel::accesskit::Live::Polite)
            && n.label()
                .is_some_and(|label| label.starts_with("Route summary ready"))
    }));
    assert!(app.wake_deadline().is_none());
    assert!(
        !app.frame(0.25),
        "a settled gallery must not draw another frame"
    );
}

#[test]
fn reduced_motion_holds_the_placeholder_and_a_retry_cancels_the_old_result() {
    let mut app = loading_gallery();
    app.set_system_reduced_motion(true);
    app.frame(0.016);
    focus_loading_command(&mut app, "route-summary-unavailable");
    let elements = app.elements();
    let result = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("summary-result"))
        .expect("result region");
    let placeholder = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("summary-placeholder-block"))
        .expect("mounted placeholder after starting the request");
    assert!(result.opacity > 0.0);
    assert_eq!(placeholder.opacity, result.opacity);
    assert!(!elements.iter().any(|element| element.key.as_deref() == Some("summary-empty")));
    let spinner_phases = |app: &Runtime<State>| {
        app.elements()
            .into_iter()
            .filter(|element| element.path.contains("/summary-progress/"))
            .map(|element| element.loop_phase)
            .collect::<Vec<_>>()
    };
    let phases = spinner_phases(&app);
    assert!(!phases.is_empty());
    advance_loading(&mut app, 20);
    assert_eq!(spinner_phases(&app), phases);
    let placeholder = app
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("summary-placeholder-block"))
        .expect("still placeholder");
    assert!(placeholder.loop_phase.is_none());
    focus_loading_command(&mut app, "route-summary-start");
    advance_loading(&mut app, 210);
    assert!(
        app.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("3 active notes in this summary"))
    );
    focus_loading_command(&mut app, "route-summary-unavailable");
    advance_loading(&mut app, 85);
    assert!(app.accessibility_tree().nodes.iter().any(|(_, n)| {
        n.live() == Some(hobel::accesskit::Live::Assertive)
            && n.label()
                .is_some_and(|label| label.starts_with("Notebook unavailable"))
    }));
    assert!(overlay_focus(&app, "route-summary-unavailable"));
    assert!(app.wake_deadline().is_none());
}
