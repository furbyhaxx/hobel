//! Headless integration and `motion_gate` tests for `Navigator`, `NavStack`, `TabNav`, and
//! predictive-Back live transforms.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use hobel::{col, el, text, BackEdge, Color, Cx, El, Env, Key, KeyEvent, Mods, Runtime};
use hobel_kit::{NavStack, NavTransition, Navigator, TabNav};

use crate::support::{find, find_key, press, settle, tick};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Route {
    Home,
    Detail(u32),
    Settings,
}

struct NavApp {
    nav: NavStack<Route>,
    builds: Arc<AtomicUsize>,
    transition: NavTransition,
    window_escapes: usize,
}

impl NavApp {
    fn new(transition: NavTransition) -> Self {
        Self { nav: NavStack::new(Route::Home), builds: Arc::new(AtomicUsize::new(0)), transition, window_escapes: 0 }
    }
}

fn nav_view(s: &NavApp, cx: &mut Cx<NavApp>) -> El {
    s.builds.fetch_add(1, Ordering::Relaxed);
    let top_id = s.nav.current_entry().id;
    Navigator::new("main-nav", &s.nav, move |route, _cx| match route {
        Route::Home => {
            let mut hero = el().key("hero-home").size(80.0, 80.0).fill(Color { r: 0.3, g: 0.5, b: 0.9, a: 1.0 });
            if top_id == 1 {
                hero = hero.matched("hero-card");
            }
            col().key("screen-home").fill(Color { r: 0.12, g: 0.14, b: 0.18, a: 1.0 }).child(hero).child(text("Home"))
        }
        Route::Detail(id) => col()
            .key(format!("screen-detail-{id}"))
            .fill(Color { r: 0.18, g: 0.20, b: 0.26, a: 1.0 })
            .child(el().key(format!("hero-detail-{id}")).matched("hero-card").size(160.0, 120.0).fill(Color {
                r: 0.3,
                g: 0.5,
                b: 0.9,
                a: 1.0,
            }))
            .child(text(format!("Detail {id}"))),
        Route::Settings => {
            col().key("screen-settings").fill(Color { r: 0.22, g: 0.18, b: 0.24, a: 1.0 }).child(text("Settings"))
        }
    })
    .transition(s.transition)
    .on_pop(|s: &mut NavApp| {
        s.nav.pop();
    })
    .build(cx)
}

#[test]
fn navigator_escape_pops_stacked_route_and_does_not_consume_at_root() {
    let mut rt = Runtime::new(NavApp::new(NavTransition::Slide), nav_view, (390.0, 844.0), Env::new(true, 1.0));
    rt.on_key = Some(|s, ev, _| {
        if ev.key == Key::Escape {
            s.window_escapes += 1;
            return true;
        }
        false
    });
    rt.frame(0.0);
    assert_eq!(rt.state.nav.current(), &Route::Home);
    assert!(find_key(&rt, "screen-home").is_some());

    // At root, Navigator does not attach `on_escape`, so Escape falls through to the window
    // (or to Android's predictive back-to-home animation).
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.window_escapes, 1, "Escape at root must fall through unconsumed");
    assert_eq!(rt.state.nav.current(), &Route::Home);

    // Push a route, settle, then press Escape -> Navigator consumes it and pops back to Home.
    rt.update(|s, _| {
        s.nav.push(Route::Detail(7));
    });
    settle(&mut rt, 1.0 / 60.0, 120);
    assert_eq!(rt.state.nav.current(), &Route::Detail(7));
    assert!(find_key(&rt, "screen-detail-7").is_some());
    // Previous route stays mounted beneath for predictive-back reveal.
    assert!(find_key(&rt, "screen-home").is_some());

    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.window_escapes, 1, "Escape while stacked must be consumed by Navigator before window on_key");
    assert_eq!(rt.state.nav.current(), &Route::Home);
    settle(&mut rt, 1.0 / 60.0, 120);

    // Now back at root, Escape falls through again.
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.window_escapes, 2, "Escape after returning to root must fall through unconsumed");
}

#[test]
fn navigator_predictive_back_drag_has_zero_view_commits_and_springs_back_on_cancel() {
    let mut rt = Runtime::new(NavApp::new(NavTransition::Slide), nav_view, (390.0, 844.0), Env::new(true, 1.0));
    rt.check_live_only(false);
    rt.frame(0.0);
    rt.update(|s, _| {
        s.nav.push(Route::Detail(1));
    });
    settle(&mut rt, 1.0 / 60.0, 120);

    let top_key = format!("main-nav/route-{}", rt.state.nav.current_entry().id);
    let rest_rect = find(&rt, &top_key).rect;
    let builds_before = rt.state.builds.load(Ordering::Relaxed);

    // Simulate predictive-Back drag from the left edge: zero view commits while dragging!
    let mut prev_x = rest_rect[0];
    for p in [0.15_f32, 0.35, 0.60, 0.85] {
        rt.set_back_gesture(p, BackEdge::Left);
        tick(&mut rt);
        assert_eq!(
            rt.state.builds.load(Ordering::Relaxed),
            builds_before,
            "predictive back drag at progress={p} must perform zero view rebuilds"
        );
        let cur_rect = find(&rt, &top_key).rect;
        assert!(
            cur_rect[0] > prev_x,
            "left-edge swipe should shift route right: prev_x={prev_x}, cur_x={}",
            cur_rect[0]
        );
        assert!(
            cur_rect[2] < rest_rect[2],
            "predictive back drag should shrink width slightly: cur_w={}, rest_w={}",
            cur_rect[2],
            rest_rect[2]
        );
        prev_x = cur_rect[0];
    }

    // Cancel the swipe: springs smoothly back to rest with zero view commits.
    rt.end_back_gesture(false);
    let mut animated_frames = 0usize;
    for _ in 0..120 {
        if rt.frame(1.0 / 60.0) {
            animated_frames += 1;
        } else {
            break;
        }
    }
    assert!(animated_frames > 2, "cancelled back swipe should animate smoothly back to rest");
    assert_eq!(
        rt.state.builds.load(Ordering::Relaxed),
        builds_before,
        "cancel spring settle must perform zero view rebuilds"
    );
    let settled_rect = find(&rt, &top_key).rect;
    assert!(
        (settled_rect[0] - rest_rect[0]).abs() < 0.5 && (settled_rect[2] - rest_rect[2]).abs() < 0.5,
        "route must return to resting rect after cancel: rest={rest_rect:?}, settled={settled_rect:?}"
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppTab {
    Home,
    Library,
}

struct TabApp {
    tabs: TabNav<AppTab, Route>,
}

fn tab_view(s: &TabApp, cx: &mut Cx<TabApp>) -> El {
    let tab_key = match s.tabs.active_tab() {
        AppTab::Home => "tab-home",
        AppTab::Library => "tab-library",
    };
    Navigator::new(tab_key, s.tabs.active_stack(), |route, _cx| match route {
        Route::Home => el().key("tab-screen-home").child(text("Tab Home")),
        Route::Detail(id) => el().key(format!("tab-screen-detail-{id}")).child(text(format!("Item {id}"))),
        Route::Settings => el().key("tab-screen-settings").child(text("Tab Settings")),
    })
    .on_pop(|s: &mut TabApp| {
        s.tabs.pop();
    })
    .build(cx)
}

#[test]
fn tab_nav_preserves_independent_stacks_across_tab_switches() {
    let state =
        TabApp { tabs: TabNav::new(AppTab::Home, [(AppTab::Home, Route::Home), (AppTab::Library, Route::Settings)]) };
    let mut rt = Runtime::new(state, tab_view, (390.0, 844.0), Env::new(true, 1.0));
    rt.frame(0.0);

    // Push Detail(10) on Home tab.
    rt.update(|s, _| {
        s.tabs.push(Route::Detail(10));
    });
    settle(&mut rt, 1.0 / 60.0, 120);
    assert!(find_key(&rt, "tab-screen-detail-10").is_some());

    // Switch to Library tab (at its root Settings).
    rt.update(|s, _| {
        s.tabs.select(AppTab::Library);
    });
    settle(&mut rt, 1.0 / 60.0, 120);
    assert!(find_key(&rt, "tab-screen-settings").is_some());

    // Switch back to Home tab: Detail(10) is preserved.
    rt.update(|s, _| {
        s.tabs.select(AppTab::Home);
    });
    settle(&mut rt, 1.0 / 60.0, 120);
    assert!(find_key(&rt, "tab-screen-detail-10").is_some());

    // Escape pops Detail(10) on Home tab back to Home.
    press(&mut rt, Key::Escape);
    settle(&mut rt, 1.0 / 60.0, 120);
    assert_eq!(rt.state.tabs.current(), &Route::Home);
}

#[test]
fn navigator_memoizes_underlying_route_across_top_route_commits() {
    struct State {
        nav: NavStack<Route>,
        counter: usize,
        home_renders: Arc<AtomicUsize>,
    }
    let home_renders = Arc::new(AtomicUsize::new(0));
    let state = State { nav: NavStack::new(Route::Home), counter: 0, home_renders: Arc::clone(&home_renders) };
    let view = |s: &State, cx: &mut Cx<State>| {
        let counter = s.counter;
        let hr = Arc::clone(&s.home_renders);
        Navigator::new("memo-nav", &s.nav, move |route, _cx| match route {
            Route::Home => {
                hr.fetch_add(1, Ordering::Relaxed);
                el().key("screen-home").child(text("Home"))
            }
            Route::Detail(id) => el().key(format!("screen-detail-{id}")).child(text(format!("Count {counter}"))),
            Route::Settings => el().key("screen-settings").child(text("Settings")),
        })
        .build(cx)
    };
    let mut rt = Runtime::new(state, view, (390.0, 844.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt.update(|s, _| {
        s.nav.push(Route::Detail(1));
    });
    settle(&mut rt, 1.0 / 60.0, 120);
    let renders_after_push = home_renders.load(Ordering::Relaxed);

    // Committing state changes on the top route must reuse the memoized previous route without
    // re-running its closure.
    for _ in 0..5 {
        rt.update(|s, _| s.counter += 1);
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(
        home_renders.load(Ordering::Relaxed),
        renders_after_push,
        "hidden previous route must stay memoized across top-route commits"
    );
}

#[test]
fn list_view_builder_virtualizes_large_lists_out_of_the_box() {
    use hobel_kit::ListView;
    use std::borrow::Cow;

    struct State {
        items: Vec<String>,
        built: Arc<AtomicUsize>,
    }
    let built = Arc::new(AtomicUsize::new(0));
    let state = State { items: (0..2_000).map(|i| format!("Row #{i}")).collect(), built: Arc::clone(&built) };
    let view = |s: &State, _cx: &mut Cx<State>| {
        ListView::builder(
            "big-feed",
            s.items.len(),
            48.0,
            |s: &State, i| Cow::Borrowed(s.items[i].as_str()),
            |s: &State, i| {
                s.built.fetch_add(1, Ordering::Relaxed);
                el().h(48.0).child(text(&s.items[i]))
            },
        )
        .gap(4.0)
        .padding(8.0)
        .build()
    };
    let mut rt = Runtime::new(state, view, (390.0, 640.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let count = built.load(Ordering::Relaxed);
    assert!(
        count > 0 && count < 120,
        "ListView::builder must mount only the viewport window + overscan (built {count} of 2000)"
    );
}

#[test]
fn navigator_push_pop_and_predictive_back_cancel_pass_motion_gate() {
    use hobel::motion_gate::{self, Run};

    motion_gate::gate_rows(
        vec![
            (
                "nav/push-pop".into(),
                Box::new(|| {
                    let mut r = Run::new(
                        Runtime::new(NavApp::new(NavTransition::Slide), nav_view, (390.0, 844.0), Env::new(true, 1.0)),
                        120.0,
                    );
                    r.idle(0.25);
                    r.step();
                    r.act("push", |rt| {
                        rt.update(|s, tx| {
                            tx.animated();
                            s.nav.push(Route::Detail(42));
                        });
                    });
                    r.play(0.6);
                    r.act("pop", |rt| {
                        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
                    });
                    r.play(0.6);
                    r.rec
                }),
            ),
            (
                "nav/predictive-back-cancel".into(),
                Box::new(|| {
                    let mut r = Run::new(
                        Runtime::new(NavApp::new(NavTransition::Slide), nav_view, (390.0, 844.0), Env::new(true, 1.0)),
                        120.0,
                    );
                    r.act("push", |rt| {
                        rt.update(|s, tx| {
                            tx.instant();
                            s.nav.push(Route::Detail(9));
                        });
                    });
                    r.idle(0.2);
                    r.step();
                    for step in 1..=20 {
                        let p = (step as f32 / 20.0) * 0.65;
                        r.act("drag", move |rt| {
                            rt.set_back_gesture(p, BackEdge::Left);
                        });
                    }
                    r.act("cancel", |rt| {
                        rt.end_back_gesture(false);
                    });
                    r.play(0.6);
                    r.rec
                }),
            ),
        ],
        &[],
    );
}
