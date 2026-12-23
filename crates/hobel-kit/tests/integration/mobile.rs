use hobel::accesskit::{Action, ActionData, Role, Toggled};
use hobel::motion_gate::{self, Run};
use hobel::test::TestApp;
use hobel::{col, el, oklch, row, text, Cx, El, Env, Key, KeyEvent, Runtime, ScrollSpec, TouchPhase};
use hobel_kit::{
    glyphs, Avatar, BottomSheet, BottomSheetState, Button, Chip, ChipVariant, EmptyState, FloatingActionButton, Kit,
    ListTile, NavDestination, NavigationBar, NavigationBarStyle, Navigator, ProgressButton, PullToRefresh,
    PullToRefreshPhase, PullToRefreshState, Scaffold, SheetDetent, SwipeAction, SwipeActionRow, SwipeActionState,
    SwipeSide, TabNav, TopAppBar, TopAppBarStyle,
};

fn bottom(rect: [f32; 4]) -> f32 {
    rect[1] + rect[3]
}

struct Shell {
    nav: TabNav<String, &'static str>,
    created: usize,
}

impl Default for Shell {
    fn default() -> Self {
        Self {
            nav: TabNav::new("library".into(), [("library".into(), "Library body"), ("notes".into(), "Notes body")]),
            created: 0,
        }
    }
}

fn shell(s: &Shell, cx: &mut Cx<Shell>) -> El {
    let k = Kit::for_cx(true, cx);
    let nav = Navigator::new("route", s.nav.active_stack(), |route, _| text(*route))
        .on_pop(|s: &mut Shell| {
            s.nav.pop();
        })
        .build(cx);
    Scaffold::new(nav)
        .top_app_bar(TopAppBar::new("Shelf").on_back("Back", |s: &mut Shell| {
            s.nav.pop();
        }))
        .navigation(
            NavigationBar::new("Sections", s.nav.active_tab())
                .destination(NavDestination::new("library", "Library", &glyphs::COPY))
                .destination(NavDestination::new("notes", "Notes", &glyphs::EYEDROPPER).badge("2"))
                .on_select(|s: &mut Shell, id| {
                    s.nav.select(id.to_owned());
                }),
        )
        .bottom_bar(el().key("mini-player").h(48.0))
        .floating_action(
            FloatingActionButton::new(&glyphs::PLUS, "Create note").on_press(|s: &mut Shell| s.created += 1),
        )
        .build(&k, cx)
}

#[test]
fn scaffold_adapts_to_width_safe_area_and_keyboard() {
    let mut app = TestApp::phone(Shell::default(), shell);
    assert_eq!(app.find_role("navigation").len(), 1);
    assert_eq!(app.find_role("tab").len(), 2);
    // Default floating navigation bar sits inset from the screen edges with equal tab widths.
    let nav_rect = app.key("navigation-bar").rect;
    assert_eq!(nav_rect[0], 16.0);
    assert_eq!(nav_rect[2], 358.0);
    assert_eq!(bottom(nav_rect), 844.0 - 34.0);
    assert!((app.key("library").rect[2] - app.key("notes").rect[2]).abs() <= 0.5);
    assert!(app.key("notes").rect[0] > app.key("library").rect[0]);
    assert_eq!(app.key("top-app-bar").role, "banner");
    assert!(app.key("app-bar-back").rect[1] >= 47.0);
    // Floating bottom bar hovers cleanly above the floating navigation capsule with an 8 pt gap.
    assert_eq!(bottom(app.key("mini-player").rect) + 8.0, nav_rect[1]);
    assert!(bottom(app.key("scaffold-fab").rect) < app.key("mini-player").rect[1]);
    app.assert_a11y_guidelines();
    app.tap_key("notes");
    assert_eq!(app.state().nav.active_tab(), "notes");
    assert!(app.find_text("Notes body").is_some());
    app.tap_key("scaffold-fab");
    assert_eq!(app.state().created, 1);
    app.set_keyboard_inset(260.0);
    assert!(app.find_key("navigation-bar").is_none());
    assert_eq!(bottom(app.key("mini-player").rect), 584.0);
    app.assert_a11y_guidelines();
    app.set_keyboard_inset(0.0);
    assert!(app.find_key("navigation-bar").is_some());

    let tablet = TestApp::tablet(Shell::default(), shell);
    tablet.assert_a11y_guidelines();
    let desktop = TestApp::new((1280.0, 800.0), Shell::default(), shell);
    for app in [tablet, desktop] {
        assert!(app.find_key("navigation-bar").is_none());
        assert_eq!(app.key("navigation-sidebar").rect[2], hobel_kit::SIDEBAR_WIDTH);
        assert_eq!(app.key("scaffold-body").rect[0], hobel_kit::SIDEBAR_WIDTH);
        assert!(app.key("notes").rect[1] > app.key("library").rect[1]);
    }
}

#[test]
fn scaffold_supports_docked_nav_and_top_bar_styles() {
    fn docked_shell(s: &Shell, cx: &mut Cx<Shell>) -> El {
        let k = Kit::for_cx(true, cx);
        Scaffold::new(el().key("hero").w_full().h_full())
            .top_app_bar(
                TopAppBar::new("Detail")
                    .style(TopAppBarStyle::Overlay)
                    .on_back("Back", |s: &mut Shell| {
                        s.nav.pop();
                    })
                    .trailing(Button::new("More").on_press(|s: &mut Shell| s.created += 1).build(&k).key("more")),
            )
            .navigation(
                NavigationBar::new("Sections", s.nav.active_tab())
                    .style(NavigationBarStyle::Docked)
                    .header(text("Workspace").key("sidebar-header").px(16.0).py(12.0))
                    .destination(NavDestination::new("library", "Library", &glyphs::COPY))
                    .destination(NavDestination::new("notes", "Notes", &glyphs::EYEDROPPER))
                    .on_select(|s: &mut Shell, id| {
                        s.nav.select(id.to_owned());
                    }),
            )
            .bottom_bar(el().key("mini-player").h(48.0))
            .build(&k, cx)
    }
    let mut app = TestApp::phone(Shell::default(), docked_shell);
    assert_eq!(app.key("navigation-bar").rect[0], 0.0);
    assert_eq!(app.key("navigation-bar").rect[2], 390.0);
    assert_eq!(bottom(app.key("navigation-bar").rect), 844.0);
    assert_eq!(bottom(app.key("mini-player").rect), app.key("navigation-bar").rect[1]);
    // Overlay top bar floats directly over the full-bleed body.
    assert_eq!(app.key("scaffold-body").rect[1], 0.0);
    assert!(app.key("app-bar-back").rect[1] >= 47.0);
    app.assert_a11y_guidelines();
    app.tap_key("more");
    assert_eq!(app.state().created, 1);

    let desktop = TestApp::new((1280.0, 800.0), Shell::default(), docked_shell);
    assert!(desktop.find_key("sidebar-header").is_some());
    assert_eq!(desktop.key("navigation-sidebar").rect[2], hobel_kit::SIDEBAR_WIDTH);
}

#[test]
fn chromeless_sheet_and_progress_button_are_accessible() {
    #[derive(Default)]
    struct ModernApp {
        sheet: BottomSheetState,
        resumed: usize,
        closed: usize,
    }
    fn view(s: &ModernApp, cx: &mut Cx<ModernApp>) -> El {
        let k = Kit::for_cx(true, cx);
        BottomSheet::new("now-playing", &s.sheet)
            .title("Now playing")
            .chromeless()
            .surface_gradient(oklch(0.24, 0.05, 225.0), oklch(0.14, 0.02, 235.0))
            .bind(|s: &mut ModernApp| &mut s.sheet)
            .on_close(|s| s.closed += 1)
            .child(text("Ambient player").key("ambient").h(120.0))
            .mount(&k, cx);
        Scaffold::new(
            col().w_full().padding(16.0).gap(12.0).child(
                ProgressButton::new("Resume · 32 min left")
                    .icon(&glyphs::CARET_RIGHT)
                    .progress(0.35)
                    .on_press(|s: &mut ModernApp| {
                        s.resumed += 1;
                        s.sheet.open(SheetDetent::Half);
                    })
                    .build(&k)
                    .key("resume-btn"),
            ),
        )
        .top_app_bar(TopAppBar::new("Podcasts").large())
        .build(&k, cx)
    }
    let mut app = TestApp::phone(ModernApp::default(), view);
    let btn = app.key("resume-btn");
    assert_eq!(btn.role, "button");
    assert_eq!(btn.label.as_deref(), Some("Resume · 32 min left"));
    assert!(btn.rect[3] >= 52.0);
    let fill = app.key("progress-button-fill");
    assert!((fill.rect[2] - btn.rect[2] * 0.35).abs() <= 1.5);
    app.assert_a11y_guidelines();

    app.tap_key("resume-btn");
    app.settle();
    assert_eq!(app.state().resumed, 1);
    assert_eq!(app.key("now-playing").role, "dialog");
    assert_eq!(app.key("now-playing").label.as_deref(), Some("Now playing"));
    assert!(app.find_key("sheet-close").is_none());
    assert_eq!(app.key("sheet-handle").rect[3], 24.0);
    app.assert_a11y_guidelines();
    app.press_back();
    app.settle();
    assert_eq!(app.state().closed, 1);
    assert!(app.find_key("now-playing").is_none());
}

#[derive(Default)]
struct SheetApp {
    sheet: BottomSheetState,
    closed: usize,
    persistent: bool,
    manual: bool,
    underneath: usize,
    long: bool,
    builds: std::cell::Cell<usize>,
}

fn sheet_view(s: &SheetApp, cx: &mut Cx<SheetApp>) -> El {
    s.builds.set(s.builds.get() + 1);
    let k = Kit::for_cx(true, cx);
    let mut sheet = BottomSheet::new("player-sheet", &s.sheet)
        .title("Now playing")
        .bind(|s: &mut SheetApp| &mut s.sheet)
        .on_close(|s| s.closed += 1)
        .child(text("Chapter one").key("chapter").h(80.0))
        .footer(el().key("sheet-footer").h(48.0));
    if s.long {
        sheet = sheet.child(el().w_full().h(1200.0));
    }
    if s.persistent {
        sheet = sheet.persistent();
    }
    let base = col().key("player-page").w_full().h_full().child(
        Button::new("Open player")
            .on_press(|s: &mut SheetApp| {
                s.underneath += 1;
                s.sheet.open(SheetDetent::Half);
            })
            .build(&k)
            .key("open-player"),
    );
    if s.manual {
        let mut overlays = Vec::new();
        sheet.build(&k, &mut overlays);
        hobel_kit::root(base, overlays)
    } else {
        sheet.mount(&k, cx);
        base
    }
}

#[test]
fn sheet_drags_without_view_updates_and_dismisses_from_escape_scrim_or_fling() {
    let mut app = TestApp::phone(SheetApp::default(), sheet_view);
    app.runtime_mut().check_live_only(false);
    app.tap_key("open-player");
    app.settle();
    assert_eq!(app.key("player-sheet").role, "dialog");
    assert_eq!(bottom(app.key("sheet-footer").rect), 810.0);
    assert!(app.key("sheet-handle").rect[1] > 400.0);
    app.assert_a11y_guidelines();
    let start = app.key("sheet-handle").rect[1] + 18.0;
    let initial_scrim = app.key("sheet-scrim").opacity;
    app.runtime_mut().touch(41, TouchPhase::Started, 195.0, start, 0.0);
    app.tick();
    let live = app.runtime().live_only_events();
    let builds = app.state().builds.get();
    app.runtime_mut().touch(41, TouchPhase::Moved, 195.0, start - 140.0, 0.1);
    app.tick();
    assert!(app.runtime().live_only_events() > live);
    assert_eq!(app.state().builds.get(), builds);
    assert_eq!(app.state().sheet.detent(), SheetDetent::Half);
    assert!((app.key("sheet-handle").rect[1] - (start - 18.0 - 140.0)).abs() <= 1.0);
    assert!(app.key("sheet-scrim").opacity > initial_scrim);
    app.runtime_mut().touch(41, TouchPhase::Moved, 195.0, start - 255.0, 0.2);
    app.tick();
    app.runtime_mut().touch(41, TouchPhase::Ended, 195.0, start - 255.0, 0.22);
    app.settle();
    assert_eq!(app.state().sheet.detent(), SheetDetent::Full);
    assert_eq!(app.key("sheet-handle").rect[1], 47.0);
    app.set_keyboard_inset(260.0);
    assert_eq!(bottom(app.key("sheet-footer").rect), 584.0);
    app.press_back();
    app.settle();
    assert_eq!(app.state().closed, 1);
    assert!(app.find_key("player-sheet").is_none());
    app.set_keyboard_inset(0.0);
    app.tap_key("open-player");
    app.settle();
    app.tap_point(190.0, 180.0);
    assert_eq!(app.state().closed, 2);
    app.settle();
    app.tap_key("open-player");
    app.settle();
    let y = app.key("sheet-handle").rect[1] + 17.0;
    app.drag((190.0, y), (190.0, y + 90.0), 2);
    assert_eq!(app.state().closed, 3);
}

#[test]
fn sheet_yields_to_scrolling_until_the_body_pulls_past_its_top() {
    let mut app = TestApp::phone(SheetApp { long: true, ..SheetApp::default() }, sheet_view);
    app.tap_key("open-player");
    app.settle();
    let y = app.key("sheet-body").rect[1] + 40.0;
    app.drag((195.0, y + 100.0), (195.0, y), 12);
    app.settle();
    assert_eq!(app.state().sheet.detent(), SheetDetent::Half);
    assert!(app.key("chapter").rect[1] < app.key("sheet-body").rect[1]);
    app.runtime_mut().update(|_: &mut SheetApp, tx| tx.scroll_to_y("sheet-body", 0.0));
    app.settle();
    app.drag((195.0, y), (195.0, y + 425.0), 30);
    app.settle();
    assert_eq!(app.state().sheet.detent(), SheetDetent::Closed);
    assert_eq!(app.state().closed, 1);
}

#[test]
fn persistent_sheet_keeps_background_interactive_with_an_explicit_overlay_list() {
    let mut app = TestApp::phone(SheetApp { persistent: true, manual: true, ..SheetApp::default() }, sheet_view);
    app.tap_key("open-player");
    app.settle();
    assert_eq!(app.key("player-sheet").role, "region");
    assert!(app.find_key("sheet-scrim").is_none());
    app.tap_key("open-player");
    assert_eq!(app.state().underneath, 2);
    app.tap_key("sheet-close");
    assert_eq!(app.state().closed, 1);
}

#[derive(Default)]
struct Widgets {
    opened: usize,
    more: usize,
    selected: bool,
    dismissed: usize,
    recovered: usize,
}

fn widgets(s: &Widgets, cx: &mut Cx<Widgets>) -> El {
    let k = Kit::for_cx(true, cx);
    col()
        .w_full()
        .h_full()
        .pt(48.0)
        .child(
            ListTile::new("First edition")
                .subtitle("Chapter 1")
                .leading(Avatar::new("Toni Morrison").squircle().build(&k).key("author"))
                .trailing(Button::new("More").on_press(|s: &mut Widgets| s.more += 1).build(&k).key("more"))
                .on_press(|s: &mut Widgets| s.opened += 1)
                .build(&k),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    Chip::new("Downloaded")
                        .variant(ChipVariant::Filter)
                        .selected(s.selected)
                        .on_press(|s: &mut Widgets| s.selected = !s.selected)
                        .build(&k)
                        .key("downloads"),
                )
                .child(
                    Chip::new("History")
                        .variant(ChipVariant::Input)
                        .on_dismiss("Remove History", |s: &mut Widgets| s.dismissed += 1)
                        .build(&k),
                ),
        )
        .child(
            EmptyState::new("No books")
                .description("Connect to your library.")
                .icon(&glyphs::SEARCH)
                .action("Connect", |s: &mut Widgets| s.recovered += 1)
                .build(&k)
                .grow(1.0),
        )
}

#[test]
fn widgets_keep_primary_and_secondary_actions_separate_and_accessible() {
    let mut app = TestApp::phone(Widgets::default(), widgets);
    assert_eq!(app.key("author").label.as_deref(), Some("Toni Morrison"));
    assert_eq!(app.key("author").rect[2], 40.0);
    assert!(app.key("tile-primary").rect[3] >= 56.0);
    app.assert_a11y_guidelines();
    app.tap_key("tile-primary");
    app.tap_key("more");
    app.tap_key("downloads");
    app.tap_key("chip-dismiss");
    app.tap_text("Connect");
    let s = app.state();
    assert_eq!((s.opened, s.more, s.selected, s.dismissed, s.recovered), (1, 1, true, 1, 1));
    let tree = app.runtime().accessibility_tree();
    assert!(tree.nodes.iter().any(|(_, n)| n.role() == Role::Button
        && n.label() == Some("Downloaded")
        && n.toggled() == Some(Toggled::True)));
}

#[derive(Default)]
struct SwipeApp {
    row: SwipeActionState,
    tapped: usize,
    pinned: usize,
    deleted: usize,
}

fn swipe_view(s: &SwipeApp, cx: &mut Cx<SwipeApp>) -> El {
    let k = Kit::for_cx(true, cx);
    let tile = ListTile::new("Chapter").on_press(|s: &mut SwipeApp| s.tapped += 1).build(&k);
    col().w_full().h_full().pt(50.0).child(
        col()
            .key("list")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(
                SwipeActionRow::new("chapter-row", "Chapter actions", &s.row, |s: &mut SwipeApp| &mut s.row, tile)
                    .leading(SwipeAction::new("pin", "Pin", |s: &mut SwipeApp| s.pinned += 1).icon(&glyphs::PLUS))
                    .trailing(SwipeAction::new("delete", "Delete", |s: &mut SwipeApp| s.deleted += 1).destructive())
                    .build(&k),
            )
            .child(el().w_full().h(1000.0)),
    )
}

#[test]
fn swipe_actions_can_be_pressed_revealed_by_key_or_invoked_accessibly() {
    let mut app = TestApp::phone(SwipeApp::default(), swipe_view);
    app.tap_point(160.0, 70.0);
    assert_eq!(app.state().tapped, 1);
    app.drag((190.0, 70.0), (253.0, 70.0), 8);
    app.settle();
    assert_eq!(app.state().row.open_side(), Some(SwipeSide::Leading));
    app.assert_a11y_guidelines();
    app.tap_key("pin");
    assert_eq!(app.state().pinned, 1);
    app.settle();
    assert!(app.runtime_mut().accessibility_action("chapter-row", Action::Focus, None));
    app.tick();
    app.press_key(Key::Left);
    app.settle();
    assert_eq!(app.state().row.open_side(), Some(SwipeSide::Trailing));
    app.press_back();
    app.settle();
    assert_eq!(app.state().row.open_side(), None);
    let tree = app.runtime().accessibility_tree();
    let action = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("chapter-row"))
        .and_then(|(_, n)| n.custom_actions().iter().find(|a| a.description == "Delete"))
        .unwrap()
        .id;
    assert!(app.runtime_mut().accessibility_action(
        "chapter-row",
        Action::CustomAction,
        Some(ActionData::CustomAction(action))
    ));
    app.tick();
    assert_eq!(app.state().deleted, 1);
    assert_eq!(app.state().tapped, 1);
}

#[derive(Default)]
struct RefreshApp {
    refresh: PullToRefreshState,
    requested: usize,
    tapped: usize,
    long: bool,
}

fn refresh_view(s: &RefreshApp, cx: &mut Cx<RefreshApp>) -> El {
    let k = Kit::for_cx(true, cx);
    let content = col()
        .child(ListTile::new("Entry").on_press(|s: &mut RefreshApp| s.tapped += 1).build(&k).key("entry"))
        .children(s.long.then(|| el().w_full().h(1000.0)));
    PullToRefresh::new("feed", &s.refresh, |s: &mut RefreshApp| &mut s.refresh, content)
        .on_refresh("Reload feed", |s| s.requested += 1)
        .build(&k)
}

#[test]
fn pull_to_refresh_handles_short_and_scrollable_content() {
    for long in [false, true] {
        let mut app = TestApp::phone(RefreshApp { long, ..RefreshApp::default() }, refresh_view);
        app.tap_key("entry");
        assert_eq!(app.state().tapped, 1);
        app.drag((150.0, 20.0), (150.0, 56.0), 8);
        app.settle();
        assert_eq!(app.state().requested, 0);
        app.drag((150.0, 20.0), (150.0, 210.0), 12);
        app.advance(0.3);
        assert_eq!(app.state().requested, 1, "long={long}");
        assert_eq!(app.state().refresh.phase(), PullToRefreshPhase::Refreshing);
        assert_eq!(app.find_role("progressbar").len(), 1);
        app.assert_a11y_guidelines();
        app.runtime_mut().update(|s, _| s.refresh.complete());
        app.settle();
        assert!(app.find_role("progressbar").is_empty());
        assert_eq!(app.state().tapped, 1);
    }
}

#[test]
fn sheet_and_swipe_pass_motion_gate() {
    fn sheet_surface(s: &SheetApp, cx: &mut Cx<SheetApp>) -> El {
        let k = Kit::for_cx(true, cx);
        BottomSheet::new("player-sheet", &s.sheet)
            .title("Now playing")
            .bind(|s: &mut SheetApp| &mut s.sheet)
            .child(text("Chapter one").h(80.0))
            .footer(el().key("sheet-footer").h(48.0))
            .mount(&k, cx);
        col().w_full().h_full().fill(k.c.bg_base)
    }
    motion_gate::gate_rows(
        vec![
            (
                "mobile/sheet".into(),
                Box::new(|| {
                    let rt = Runtime::new(SheetApp::default(), sheet_surface, (390.0, 844.0), Env::new(true, 1.0));
                    let mut run = Run::new(rt, 120.0);
                    run.step();
                    run.act("open", |rt| rt.update(|s, _| s.sheet.open(SheetDetent::Half)));
                    run.play(0.6);
                    let (x, y) = run.rt.find("sheet-handle").unwrap();
                    run.act("grab", |rt| rt.pointer_down(x, y));
                    for i in 1..=30 {
                        run.act("drag", |rt| rt.pointer_move(x, y - i as f32 * 9.0));
                    }
                    run.act("snap", |rt| rt.pointer_up(x, y - 270.0));
                    run.play(0.6);
                    run.act("dismiss", |rt| {
                        rt.key(KeyEvent::from(Key::Escape));
                    });
                    run.play(0.6);
                    run.quiet();
                    run.play(0.3);
                    run.rec
                }),
            ),
            (
                "mobile/swipe".into(),
                Box::new(|| {
                    let rt = Runtime::new(SwipeApp::default(), swipe_view, (390.0, 844.0), Env::new(true, 1.0));
                    let mut run = Run::new(rt, 120.0);
                    run.step();
                    run.act("grab", |rt| rt.pointer_down(190.0, 70.0));
                    for i in 1..=20 {
                        run.act("swipe", |rt| rt.pointer_move(190.0 + i as f32 * 3.0, 70.0));
                    }
                    run.act("settle", |rt| rt.pointer_up(250.0, 70.0));
                    run.play(0.6);
                    run.act("close", |rt| {
                        rt.update(|s, _| s.row.close());
                    });
                    run.play(0.6);
                    run.quiet();
                    run.play(0.3);
                    run.rec
                }),
            ),
        ],
        &[],
    );
}
