use std::cell::Cell;

use hobel::{ScrollSpec, TouchPhase, el, test::TestApp};

use super::*;

const G: Geometry = Geometry { width: 320.0, sign: 1.0, reduced: false, offscreen: 1 };

#[test]
fn projection_cancellation_and_reversal() {
    let mut pager = PagerState::new(4);
    assert_eq!(pager.phase(), PagerPhase::Idle);
    pager.dispatch(PagerEvent::Start(0.0), Some(G));
    pager.dispatch(PagerEvent::Move(-64.0), Some(G));
    assert_eq!(pager.position(), 0.2);
    pager.dispatch(PagerEvent::Release(-1200.0), Some(G));
    assert_eq!(pager.selected(), 1);
    assert_eq!(pager.phase(), PagerPhase::Snapping { origin: 0 });
    pager.dispatch(PagerEvent::Start(-96.0), Some(G));
    assert_eq!(pager.position(), 0.3);
    pager.dispatch(PagerEvent::Settled, None);
    assert!(matches!(pager.phase(), PagerPhase::Dragging { .. }));
    pager.dispatch(PagerEvent::Move(32.0), Some(G));
    pager.dispatch(PagerEvent::Release(600.0), Some(G));
    assert_eq!(pager.selected(), 0);
    pager.dispatch(PagerEvent::Settled, None);
    assert_eq!(pager.phase(), PagerPhase::Idle);
    pager.dispatch(PagerEvent::Start(0.0), Some(G));
    pager.dispatch(PagerEvent::Move(-290.0), Some(G));
    pager.dispatch(PagerEvent::Cancel, Some(G));
    assert_eq!(pager.selected(), 0);
    assert_eq!(pager.position(), 0.0);
}

#[test]
fn both_edges_resist_and_programmatic_jump_cancels_drag() {
    let mut pager = PagerState::new(3);
    pager.dispatch(PagerEvent::Start(0.0), Some(G));
    pager.dispatch(PagerEvent::Move(160.0), Some(G));
    assert!((-0.5..0.0).contains(&pager.position()));
    assert!(pager.go_to(usize::MAX));
    pager.dispatch(PagerEvent::Release(4000.0), Some(G));
    assert_eq!(pager.selected(), 2);
    pager.dispatch(PagerEvent::Start(0.0), Some(G));
    pager.dispatch(PagerEvent::Move(-160.0), Some(G));
    assert!(pager.position() > 2.0 && pager.position() < 2.5);
    pager.dispatch(PagerEvent::Release(-4000.0), Some(G));
    assert_eq!(pager.selected(), 2);
    pager.set_page_count(1);
    assert_eq!(pager.selected(), 0);
    assert_eq!(pager.phase(), PagerPhase::Idle);
}

struct Gallery {
    pager: PagerState,
    builds: Cell<usize>,
    mounted: Cell<u64>,
    neighbours: usize,
    rtl: bool,
    reduced: bool,
}

impl Default for Gallery {
    fn default() -> Self {
        Self {
            pager: PagerState::new(8),
            builds: Cell::new(0),
            mounted: Cell::new(0),
            neighbours: 1,
            rtl: false,
            reduced: false,
        }
    }
}

fn view(s: &Gallery, cx: &mut Cx<Gallery>) -> El {
    cx.reduced_motion(s.reduced);
    let k = Kit::for_cx(false, cx);
    s.builds.set(s.builds.get() + 1);
    s.mounted.set(0);
    Pager::new("gallery", "Photos", &s.pager, |s: &mut Gallery| &mut s.pager)
        .offscreen(s.neighbours)
        .build(&k, cx, |i, _| {
            s.mounted.set(s.mounted.get() | (1 << i));
            col()
                .key(format!("list-{i}"))
                .w_full()
                .h_full()
                .scroll(ScrollSpec::default())
                .child(el().key(format!("item-{i}")).w_full().h(1200.0))
        })
        .dir(if s.rtl { Direction::Rtl } else { Direction::Ltr })
}

fn gallery(s: Gallery) -> TestApp<Gallery> {
    let mut app = TestApp::new((320.0, 480.0), s, view).touch(true);
    app.settle();
    app
}

#[test]
fn builds_only_the_configured_window_and_hides_inactive_pages() {
    let mut s = Gallery { neighbours: 2, ..Gallery::default() };
    s.pager.go_to(4);
    let mut app = gallery(s);
    assert_eq!(app.state().mounted.get(), 0b01111100);
    assert!(app.key("gallery-page-3").inert);
    assert!(!app.key("gallery-page-4").inert);
    app.state_mut().pager.go_to(7);
    app.runtime_mut().invalidate();
    app.settle();
    assert_eq!(app.state().mounted.get(), 0b11100000);
    app.state_mut().pager.set_page_count(0);
    app.runtime_mut().invalidate();
    app.settle();
    assert_eq!(app.state().mounted.get(), 0);
}

#[test]
fn touch_tracks_without_commits_then_springs_to_rest() {
    let mut app = gallery(Gallery::default());
    app.runtime_mut().touch(5, TouchPhase::Started, 280.0, 120.0, 0.0);
    app.tick();
    app.runtime_mut().touch(5, TouchPhase::Moved, 220.0, 120.0, 0.02);
    app.tick();
    let builds = app.state().builds.get();
    app.runtime_mut().touch(5, TouchPhase::Moved, 80.0, 120.0, 0.04);
    app.tick();
    assert_eq!(app.state().builds.get(), builds);
    assert!(app.state().pager.position() > 0.5);
    assert!((app.key("gallery-page-0").rect[0] + 200.0).abs() < 1.0);
    app.runtime_mut().touch(5, TouchPhase::Ended, 80.0, 120.0, 0.06);
    app.tick();
    assert!(matches!(app.state().pager.phase(), PagerPhase::Snapping { .. }));
    let remaining = app.key("gallery-page-1").rect[0];
    assert!(remaining > 0.0 && remaining <= 120.0, "remaining travel: {remaining}");
    app.settle();
    assert_eq!(app.state().pager.phase(), PagerPhase::Idle);
    assert_eq!(app.state().pager.selected(), 1);
    assert!(app.key("gallery-page-1").rect[0].abs() < 1.0);
}

#[test]
fn vertical_scroll_stays_with_the_page() {
    let mut app = gallery(Gallery::default());
    app.drag((120.0, 300.0), (135.0, 80.0), 12);
    assert!(app.key("item-0").rect[1] < -100.0);
    assert_eq!(app.state().pager.phase(), PagerPhase::Idle);
    assert_eq!(app.state().pager.selected(), 0);
}

#[test]
fn dragging_selectable_text_with_a_mouse_does_not_page() {
    fn selectable(s: &PagerState, cx: &mut Cx<PagerState>) -> El {
        Pager::new("reader", "Reader", s, |s| s).build(&Kit::for_cx(false, cx), cx, |_, _| {
            hobel::text("A paragraph of text to select with a mouse")
                .font(hobel::TextStyle::new(16.0, 400.0))
                .size(320.0, 40.0)
                .selectable(true)
        })
    }
    let mut app = TestApp::new((320.0, 200.0), PagerState::new(3), selectable);
    app.settle();
    app.drag((245.0, 12.0), (20.0, 12.0), 10);
    assert_eq!(app.state().selected(), 0);
    assert_eq!(app.state().phase(), PagerPhase::Idle);
}

#[test]
fn no_neighbours_still_allows_a_swipe() {
    let mut app = gallery(Gallery { neighbours: 0, ..Gallery::default() });
    assert_eq!(app.state().mounted.get(), 1);
    app.drag((270.0, 110.0), (40.0, 110.0), 10);
    assert_eq!(app.state().mounted.get(), 2);
    assert_eq!(app.state().pager.selected(), 1);
    assert_eq!(app.key("gallery-page-1").rect[0], 0.0);
}

#[test]
fn rtl_reverses_page_order_swipe_and_keyboard() {
    let mut app = gallery(Gallery { rtl: true, ..Gallery::default() });
    assert_eq!(app.key("gallery-page-1").rect[0], -320.0);
    app.drag((45.0, 130.0), (260.0, 130.0), 12);
    app.settle();
    assert_eq!(app.state().pager.selected(), 1);
    assert!(app.key("gallery-page-1").rect[0].abs() < 1.0);
    app.press_key(Key::Tab);
    app.press_key(Key::Left);
    assert_eq!(app.state().pager.selected(), 2);
    app.press_key(Key::Right);
    assert_eq!(app.state().pager.selected(), 1);
    app.press_key(Key::End);
    assert_eq!(app.state().pager.selected(), 7);
    app.press_key(Key::Home);
    assert_eq!(app.state().pager.selected(), 0);
}

#[test]
fn reduced_motion_changes_selection_without_a_slide() {
    let mut app = gallery(Gallery { reduced: true, ..Gallery::default() });
    app.drag((280.0, 130.0), (60.0, 130.0), 12);
    assert_eq!(app.state().pager.selected(), 1);
    assert_eq!(app.state().pager.phase(), PagerPhase::Idle);
    assert_eq!(app.key("gallery-page-1").rect[0], 0.0);
}

#[test]
fn tabs_and_swipes_share_selection_without_resetting_stacks() {
    type Tabs = SwipeableTabView<&'static str, usize>;
    fn tabs(s: &Tabs, cx: &mut Cx<Tabs>) -> El {
        s.build(
            "tabs",
            "Sections",
            |s| s,
            &Kit::for_cx(false, cx),
            cx,
            |_, stack, _| el().key(format!("route-{}", stack.current())).w_full().h_full(),
        )
    }
    let mut state = Tabs::new(TabNav::new("two", [("one", 1), ("two", 2), ("three", 3)]));
    assert_eq!(state.pager().selected(), 1);
    state.active_stack_mut().push(42);
    let mut app = TestApp::phone(state, tabs);
    app.settle();
    app.drag((320.0, 250.0), (60.0, 250.0), 12);
    app.settle();
    assert_eq!(app.state().nav().active_tab(), &"three");
    assert_eq!(app.state().pager().selected(), 2);
    assert!(!app.state_mut().select("absent"));
    assert!(app.state_mut().select("two"));
    app.runtime_mut().invalidate();
    app.settle();
    assert_eq!(app.state().pager().selected(), 1);
    assert_eq!(app.state().nav().current(), &42);
    assert_eq!(app.key("route-42").rect[0], 0.0);
}
