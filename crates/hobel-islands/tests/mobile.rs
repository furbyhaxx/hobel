use hobel::{
    Color, Cx, El, Ime, Key, Mods, SystemContrast, TextEdit, TouchPhase,
    accesskit::{Action, ActionData},
    col, el,
    test::TestApp,
};
use hobel_islands::{
    IslandsTheme,
    mobile::{
        ComposerAction, IslandsBottomSheet, IslandsDrawer, IslandsToolDock, MobileComposerBox,
        MobileQuestionnaireDock, PhoneAppBar, PhoneAppBarAction,
    },
};
use hobel_kit::{
    BottomSheetState, NavigationDrawerState, RouteTapPolicy, SheetDetent, ToolDockBadge,
    ToolDockEvent, ToolDockItem, ToolDockState,
    headless::questionnaire::{
        Question, QuestionKind, QuestionOption, QuestionnaireEffect, QuestionnaireModel,
        QuestionnaireState, Step,
    },
    move_item,
};

const PHONES: [(f32, f32); 2] = [(360.0, 740.0), (390.0, 844.0)];

#[derive(Default)]
struct Workspace {
    drawer: NavigationDrawerState,
    sheet: BottomSheetState,
    dock: ToolDockState,
    tools: Vec<ToolDockItem>,
    draft: TextEdit,
    running: bool,
    route: bool,
}

fn workspace(s: &Workspace, cx: &mut Cx<Workspace>) -> El {
    let theme = IslandsTheme::default();
    let header = PhoneAppBar::new("bar", "Workspace", 0.9, |s: &mut Workspace, event, _| {
        if event == PhoneAppBarAction::Drawer {
            s.drawer.open();
        }
    })
    .attention(true)
    .back(true)
    .overflow(true)
    .eyebrow("Project")
    .build(&theme, cx);
    let composer = MobileComposerBox::new(
        "composer",
        &s.draft,
        |s: &mut Workspace| &mut s.draft,
        |s, event, _| match event {
            ComposerAction::Send => s.running = true,
            ComposerAction::Stop => s.running = false,
            _ => {}
        },
    )
    .running(s.running)
    .above_tool_dock(!s.tools.is_empty())
    .build(&theme, cx);
    let dock = IslandsToolDock::new(
        "dock",
        "Tools",
        &s.dock,
        &s.tools,
        |s: &mut Workspace| &mut s.dock,
        |s, event, _| {
            if let ToolDockEvent::Move { from, to } = event {
                assert!(move_item(&mut s.tools, from, to));
            }
        },
    )
    .active("files")
    .tabs_sheet(2, "Show tabs", |s, _| s.sheet.open(SheetDetent::Half));
    let page = col()
        .w_full()
        .h_full()
        .child(header)
        .child(el().grow(1.0))
        .child(composer)
        .children(
            (!s.tools.is_empty())
                .then(|| dock.build(&theme, cx))
                .flatten(),
        );
    IslandsBottomSheet::new(
        "tabs",
        "Tabs",
        &s.sheet,
        "dock-tabs",
        |s: &mut Workspace| &mut s.sheet,
    )
    .child(el().h(120.0))
    .mount(&theme, cx);
    let mut drawer = IslandsDrawer::new(
        "nav",
        "Navigation",
        &s.drawer,
        "bar-drawer",
        |s: &mut Workspace| &mut s.drawer,
    )
    .route(
        "group",
        "Group",
        s.route,
        RouteTapPolicy::KeepOpen,
        |s, _| s.route = true,
    )
    .footer(el().key("footer").h(48.0));
    if s.route {
        for i in 0..28 {
            drawer = drawer.contextual_item(
                i.to_string(),
                format!("Destination {i}"),
                false,
                RouteTapPolicy::CloseDrawer,
                |s, _| s.route = false,
            );
        }
    }
    drawer.build(page, &theme, cx)
}

fn phone(size: (f32, f32)) -> TestApp<Workspace> {
    let tools = vec![
        ToolDockItem::new("files", "Files").icon(&hobel_icons::FOLDER),
        ToolDockItem::new("notes", "Notes").badge(ToolDockBadge::Dot),
        ToolDockItem::new("tasks", "Tasks").badge(ToolDockBadge::Count(2)),
    ];
    let mut app = TestApp::new(
        size,
        Workspace {
            tools,
            ..Workspace::default()
        },
        workspace,
    )
    .touch(true);
    app.runtime_mut().poll = Some(|s, now, _| s.dock.poll(now));
    app
}

fn forced<S: 'static>(app: &mut TestApp<S>) {
    app.runtime_mut().set_system_text_scale(2.0);
    app.runtime_mut().set_system_contrast(Some(SystemContrast {
        window: Color::WHITE,
        text: Color::BLACK,
        highlight: Color::BLACK,
        highlight_text: Color::WHITE,
        button: Color::BLACK,
        button_text: Color::WHITE,
        disabled: Color::BLACK,
        link: Color::BLACK,
    }));
    app.settle();
}

fn idle<S: 'static>(app: &mut TestApp<S>) {
    app.settle();
    assert_eq!(app.runtime().wake_deadline(), None);
    assert!(!(0..120).any(|_| app.tick()));
    assert!(app.a11y_issues().is_empty(), "{:?}", app.a11y_issues());
}

#[test]
fn header_targets_and_keyboard_insets() {
    for (w, h) in PHONES {
        let mut app = phone((w, h)).safe_area([24.0, 0.0, 20.0, 0.0]);
        for scaled in [false, true] {
            if scaled {
                forced(&mut app);
            }
            idle(&mut app);
            if scaled {
                assert_eq!(app.key("bar").fill, Color::WHITE);
            }
            assert_eq!(app.key("bar").rect, [0.0, 0.0, w, 76.0]);
            for key in [
                "bar-back",
                "bar-drawer",
                "bar-context",
                "bar-search",
                "bar-overflow",
                "composer-mode",
                "composer-model",
                "composer-send",
                "composer-attach",
                "dock-tabs",
            ] {
                let target = app.key(key);
                let [x, _, width, height] = target.rect;
                assert!(
                    width >= 44.0 && height >= 44.0 && x >= 0.0 && x + width <= w,
                    "{key}: {:?}",
                    target.rect
                );
                assert_eq!(target.role, "button");
                assert!(target.label.is_some());
            }
            assert_eq!(app.key("dock").rect[3], 76.0);
            let base = app.key("composer").rect[3];
            assert!(base <= 96.0, "{base}");
            for inset in [12.0_f32, 260.0] {
                app.set_keyboard_inset(inset);
                app.settle();
                assert!(app.find_key("dock").is_none());
                assert_eq!(app.key("composer").rect[3], base + inset.max(20.0));
                let [_, y, _, height] = app.key("composer-controls").rect;
                assert_eq!(y + height, h - inset.max(20.0) - 4.0);
            }
            app.set_keyboard_inset(0.0);
        }
    }
}

#[test]
fn composer_preserves_ime_and_caps_at_six_lines() {
    let mut app = TestApp::phone(Workspace::default(), workspace).safe_area([0.0, 0.0, 16.0, 0.0]);
    let base = app.key("composer").rect[3] - 16.0;
    assert!(base <= 96.0);
    app.tap_key("composer-input");
    app.runtime_mut()
        .ime(Ime::Preedit("文".into(), None, Vec::new()));
    app.runtime_mut().ime(Ime::Commit("文章".into()));
    app.settle();
    assert_eq!(app.state().draft.text, "文章");
    assert_eq!(app.key("composer").rect[3], base + 16.0);
    app.runtime_mut().ime(Ime::Commit("\n2\n3\n4\n5\n6".into()));
    app.settle();
    let six = app.key("composer").rect[3];
    assert!(six > base + 16.0);
    app.runtime_mut().ime(Ime::Commit("\n7\n8".into()));
    app.settle();
    assert_eq!(app.key("composer").rect[3], six);
    app.tap_key("composer-send");
    app.tap_key("composer-stop");
    assert!(!app.state().running);
}

#[test]
fn modal_drawer_leaves_twenty_points_and_scrolls_only_the_middle() {
    for (w, h) in PHONES {
        let mut app = phone((w, h));
        if w == 390.0 {
            forced(&mut app);
        }
        app.tap_key("bar-drawer");
        idle(&mut app);
        assert_eq!(app.key("nav").rect, [0.0, 0.0, w - 20.0, h]);
        let header = app.key("nav-close").rect;
        assert!(header[3] >= 48.0 && header[2] == w - 20.0);
        app.tap_point(w - 26.0, header[3] * 0.5);
        app.settle();
        assert!(!app.state().drawer.is_open());
        assert!(app.key("bar-drawer").focused);
        app.tap_key("bar-drawer");
        app.settle();
        app.tap_key("nav-route-group");
        app.settle();
        let footer = app.key("footer").rect;
        let start = app.key("nav-item-0").rect[1];
        app.drag((170.0, 500.0), (170.0, 300.0), 12);
        app.settle();
        assert!(app.key("nav-item-0").rect[1] < start);
        assert_eq!(app.key("footer").rect, footer);
        assert_eq!(app.key("nav-close").rect, header);
        app.press_back();
        idle(&mut app);
    }
}

#[test]
fn reduced_motion_opens_immediately_and_sheet_handle_changes_detents() {
    let mut app = phone(PHONES[0]);
    app.runtime_mut().set_system_reduced_motion(true);
    app.tick();
    app.tap_key("bar-drawer");
    assert_eq!(app.key("nav").rect, [0.0, 0.0, 340.0, 740.0]);
    app.tap_key("nav-route-group");
    app.settle();
    app.tap_key("nav-item-0");
    assert!(!app.state().drawer.is_open() && !app.state().route);
    app.tap_key("dock-tabs");
    assert_eq!(app.key("tabs").rect, [0.0, 370.0, 360.0, 370.0]);
    app.drag((120.0, 382.0), (120.0, 80.0), 12);
    idle(&mut app);
    assert_eq!(app.state().sheet.detent(), SheetDetent::Full);
    app.tap_key("tabs-close");
    idle(&mut app);
    assert!(app.key("dock-tabs").focused);
}

#[test]
fn dock_reorder_and_modal_sheet_restore_focus() {
    let mut app = phone(PHONES[0]);
    let [x, y, w, h] = app.key("dock-tool-files").rect;
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    app.runtime_mut().touch(1, TouchPhase::Started, x, y, 0.0);
    app.advance(0.4);
    app.runtime_mut()
        .touch(1, TouchPhase::Moved, x + w * 1.2, y, 0.0);
    app.tick();
    assert!(app.find_key("dock-insertion").is_some());
    app.runtime_mut()
        .touch(1, TouchPhase::Ended, x + w * 1.2, y, 0.0);
    app.settle();
    assert_eq!(app.state().tools[1].id(), "files");
    let action = app
        .runtime()
        .accessibility_tree()
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("dock-tool-files"))
        .and_then(|(_, n)| {
            n.custom_actions()
                .iter()
                .find(|a| a.description == "Move earlier")
        })
        .map(|a| a.id);
    let Some(action) = action else {
        panic!("missing accessible reorder")
    };
    assert!(app.runtime_mut().accessibility_action(
        "dock-tool-files",
        Action::CustomAction,
        Some(ActionData::CustomAction(action))
    ));
    app.settle();
    assert_eq!(app.state().tools[0].id(), "files");
    for scaled in [false, true] {
        if scaled {
            forced(&mut app);
        }
        app.tap_key("dock-tabs");
        idle(&mut app);
        if scaled {
            assert_eq!(app.key("tabs").fill, Color::WHITE);
        }
        assert_eq!(app.key("tabs").rect, [0.0, 370.0, 360.0, 370.0]);
        assert!(app.key("tabs-close").focused);
        app.press_back();
        idle(&mut app);
        assert!(app.key("dock-tabs").focused);
    }
}

struct Survey {
    form: QuestionnaireState,
    submitted: bool,
    blocked: bool,
    parked: bool,
    queue: bool,
}

fn survey(size: (f32, f32)) -> TestApp<Survey> {
    let question = Question {
        label: "Choose an option".into(),
        kind: QuestionKind::Single,
        required: true,
        allow_custom: false,
        options: vec![
            QuestionOption {
                id: "first".into(),
                label: "First".into(),
                detail: Some("Details".into()),
                recommended: true,
                has_preview: true,
            },
            QuestionOption {
                id: "last".into(),
                label: "Last".into(),
                detail: None,
                recommended: false,
                has_preview: false,
            },
        ],
    };
    let Ok(model) = QuestionnaireModel::new(vec![question]) else {
        panic!("valid questionnaire")
    };
    let state = Survey {
        form: QuestionnaireState::new(model),
        submitted: false,
        blocked: false,
        parked: false,
        queue: false,
    };
    TestApp::new(size, state, |s, cx| {
        let dock = MobileQuestionnaireDock::new(
            "form",
            &s.form,
            |s: &mut Survey| &mut s.form,
            |s, effect, _| match effect {
                QuestionnaireEffect::Submit => s.submitted = true,
                QuestionnaireEffect::SubmitBlocked(_) => s.blocked = true,
                QuestionnaireEffect::Park => s.parked = true,
                _ => panic!("internal effect"),
            },
        )
        .preview(|_, _| el().key("tall").h(950.0).w_full())
        .waiting(2, |s, _| s.queue = true)
        .build(&IslandsTheme::default(), cx);
        col().w_full().h_full().child(el().grow(1.0)).child(dock)
    })
    .touch(true)
}

#[test]
fn tall_preview_scrolls_continuously_between_fixed_controls() {
    for (w, h) in PHONES {
        let mut app = survey((w, h));
        if w == 390.0 {
            forced(&mut app);
        }
        app.tap_key("form-waiting");
        assert!(app.state().queue);
        app.tap_key("form-preview-0");
        idle(&mut app);
        assert!(app.key("form").rect[3] <= h * 0.70 + 0.5);
        let header = app.key("form-step").rect;
        let footer = app.key("form-review").rect;
        let start = app.key("tall").rect[1];
        let [_, y, _, height] = app.key("form-body").rect;
        app.drag((160.0, y + height - 32.0), (160.0, y + height - 140.0), 20);
        app.settle();
        let moved = start - app.key("tall").rect[1];
        assert!(moved > 0.0 && moved < 950.0, "{moved}");
        for _ in 0..6 {
            app.drag((160.0, y + height - 16.0), (160.0, y + 20.0), 12);
            app.settle();
        }
        assert_eq!(app.key("form-step").rect, header);
        assert_eq!(app.key("form-review").rect, footer);
        let [_, top, _, row] = app.key("form-option-1").rect;
        assert!(row >= 44.0 && top >= y && top + row <= y + height + 0.5);
        app.tap_key("form-option-1");
        app.tap_key("form-review");
        app.tap_key("form-submit");
        assert!(app.state().submitted);
    }
}

#[test]
fn keyboard_moves_the_highlight_and_advances_to_review() {
    let mut app = survey(PHONES[0]);
    assert!(
        app.runtime_mut()
            .accessibility_action("form-option-0", Action::Focus, None)
    );
    app.tick();
    app.press_key(Key::Down);
    app.settle();
    assert!(app.key("form-option-1").focused);
    app.press_key(Key::Enter);
    app.settle();
    assert_eq!(app.state().form.current_step(), Step::Review);
    assert!(
        app.state()
            .form
            .draft(0)
            .is_some_and(|d| d.selected_option_ids.contains("last"))
    );
    assert!(!app.state().submitted);
}

#[test]
fn review_blocks_missing_answers_and_notes_isolate_shortcuts() {
    let mut app = survey(PHONES[0]);
    app.tap_key("form-review");
    app.tap_key("form-submit");
    assert!(app.state().blocked && !app.state().submitted);
    app.settle();
    app.tap_key("form-back");
    app.settle();
    assert_eq!(app.state().form.current_step(), Step::Question(0));
    app.tap_key("form-toggle-note-0");
    app.settle();
    assert!(app.key("form-note-first").focused);
    app.type_text("1np");
    assert!(app.state().form.draft(0).is_some_and(
        |d| d.selected_option_ids.is_empty() && d.option_notes()["first"].text == "1np"
    ));
    app.press_key(Key::Escape);
    assert!(app.key("form-option-0").focused && !app.state().parked);
    app.press_key(Key::Escape);
    assert!(app.state().parked);
    app.tap_key("form-option-0");
    let mods = Mods {
        ctrl: true,
        ..Mods::default()
    };
    app.press_key_with_mods(Key::Enter, mods);
    assert_eq!(app.state().form.current_step(), Step::Review);
    assert!(!app.state().submitted);
    app.press_key_with_mods(Key::Enter, mods);
    assert!(app.state().submitted);
}
