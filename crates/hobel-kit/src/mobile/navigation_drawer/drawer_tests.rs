use hobel::{Cx, El, Key, accesskit::Action, col, el, test::TestApp};

use super::{NavigationDrawer, NavigationDrawerItem, NavigationDrawerState, RouteTapPolicy};
use crate::Kit;

#[derive(Default)]
struct Workspace {
    drawer: NavigationDrawerState,
    route: Option<usize>,
    page_presses: usize,
    overflow: bool,
}

fn view(s: &Workspace, cx: &mut Cx<Workspace>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    let body = col()
        .child(
            el().key("opener")
                .size(100.0, 48.0)
                .label("Open navigation")
                .focusable(true)
                .on_press(|s: &mut Workspace| s.drawer.open()),
        )
        .child(
            el().key("page-action")
                .size(100.0, 48.0)
                .label("Page action")
                .focusable(true)
                .on_press(|s: &mut Workspace| s.page_presses += 1),
        );
    let mut drawer =
        NavigationDrawer::new("drawer", "Navigation", &s.drawer, "opener", |s: &mut Workspace| &mut s.drawer)
            .route(
                NavigationDrawerItem::new("group", "Group", |s: &mut Workspace, _| s.route = Some(0))
                    .active(s.route == Some(0))
                    .tap_policy(RouteTapPolicy::KeepOpen),
            )
            .footer(
                el().key("footer")
                    .w_full()
                    .h(48.0)
                    .label("Footer action")
                    .focusable(true)
                    .on_press(|s: &mut Workspace| s.drawer.close()),
            );
    if s.route == Some(0) || s.overflow {
        let count = if s.overflow { 40 } else { 1 };
        for i in 0..count {
            drawer = drawer.contextual_item(
                NavigationDrawerItem::new(i.to_string(), format!("Destination {i}"), move |s: &mut Workspace, _| {
                    s.route = Some(i + 1)
                })
                .tap_policy(RouteTapPolicy::CloseDrawer),
            );
        }
    }
    drawer.build(body, &k, cx)
}

#[test]
fn phone_width_leaves_only_twenty_points_of_scrim_and_the_whole_header_closes() {
    for (w, h) in [(360.0, 740.0), (390.0, 844.0)] {
        let mut app = TestApp::new((w, h), Workspace::default(), view).touch(true);
        app.tap_key("opener");
        assert_eq!(app.key("drawer").rect, [0.0, 0.0, w - 20.0, h]);
        let [x, y, width, height] = app.key("drawer-close").rect;
        assert_eq!(width, w - 20.0);
        assert!(height >= 48.0);
        assert!(app.key("drawer-close").focused);
        app.tap_point(x + width / 2.0, y + height / 2.0);
        assert!(!app.state().drawer.is_open());
        assert!(app.key("opener").focused);
    }
}

#[test]
fn routes_choose_their_dismissal_policy_and_the_modal_traps_focus() {
    let mut app = TestApp::phone(Workspace::default(), view);
    app.tap_key("opener");
    assert!(!app.runtime_mut().accessibility_action("page-action", Action::Click, None));
    app.press_key(Key::Tab);
    assert!(app.key("drawer-route-group").focused);
    app.press_key(Key::Tab);
    assert!(app.key("footer").focused);
    app.press_key(Key::Tab);
    assert!(app.key("drawer-close").focused);
    app.tap_key("drawer-route-group");
    assert_eq!(app.state().route, Some(0));
    assert!(app.state().drawer.is_open());
    app.tap_key("drawer-route-0");
    assert_eq!(app.state().route, Some(1));
    assert!(!app.state().drawer.is_open());
    assert!(app.key("opener").focused);
    assert_eq!(app.state().page_presses, 0);
}

#[test]
fn escape_and_touching_the_scrim_dismiss_and_restore_focus() {
    let mut app = TestApp::phone(Workspace::default(), view);
    app.tap_key("opener");
    app.press_back();
    assert!(!app.state().drawer.is_open());
    assert!(app.key("opener").focused);
    app.tap_key("opener");
    app.tap_point(380.0, 400.0);
    assert!(!app.state().drawer.is_open());
    assert!(app.key("opener").focused);
}

#[test]
fn swiping_moves_top_level_and_context_rows_together_but_not_header_or_footer() {
    let mut app = TestApp::phone(Workspace { overflow: true, ..Workspace::default() }, view);
    app.tap_key("opener");
    let header = app.key("drawer-close").rect;
    let footer = app.key("footer").rect;
    let group_before = app.key("drawer-route-group").rect[1];
    let destination_before = app.key("drawer-route-0").rect[1];
    app.drag((160.0, 430.0), (160.0, 212.0), 12);
    app.settle();
    let group_after = app.key("drawer-route-group").rect[1];
    let destination_after = app.key("drawer-route-0").rect[1];
    assert!(group_after < group_before);
    assert_eq!(destination_after - group_after, destination_before - group_before);
    assert_eq!(app.key("drawer-close").rect, header);
    assert_eq!(app.key("footer").rect, footer);
    assert!(app.state().drawer.is_open());
}
