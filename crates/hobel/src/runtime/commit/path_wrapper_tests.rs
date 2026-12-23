//! Hobel's own wrappers around the app's view come and go. What they hold stays where it was.
use std::borrow::Cow;

use super::wraps_view;
use crate::titlebar::linux::Sides;
use crate::{Cx, El, Env, GrowthSpec, Runtime, ScrollSpec, Transition, col, el, row};

#[derive(Default)]
struct App {
    toast: bool,
    /// Another overlay is up the whole time.
    company: bool,
    /// The body sits beside a full-window layer instead of being the root itself.
    layered: bool,
    pasted: usize,
}

/// A button, a plain list and a windowed one. Nothing above them has a key, so only their places
/// name them.
fn view(s: &App, cx: &mut Cx<App>) -> El {
    if s.company {
        cx.push_overlay(el().key("company").absolute(200.0, 300.0).size(80.0, 30.0));
    }
    if s.toast {
        cx.push_overlay(
            el().key("toast").absolute(10.0, 300.0).size(80.0, 30.0)
                .transition(Transition::offset(0.0, 40.0).combined(Transition::opacity())),
        );
        cx.push_overlay(el().key("plain-toast").absolute(100.0, 300.0).size(80.0, 30.0));
    }
    let plain = col().key("plain").w(150.0).h_full().scroll(ScrollSpec::default())
        .children((0..40).map(|i| el().key(format!("plain-{i}")).w_full().h(30.0)));
    let windowed = col().key("windowed").w(150.0).h_full().scroll(ScrollSpec::default()).child(
        col().w_full().growth(GrowthSpec::default()).virtual_rows(
            200,
            30.0,
            |_: &App, i| Cow::Owned(format!("row-{i}")),
            |_: &App, _| el().w_full().h(30.0),
        ),
    );
    let body = col().w_full().h_full()
        .child(el().key("find").label("Find").size(100.0, 40.0).role("button").focusable(true).on_press(|_: &mut App| {}))
        .child(row().w_full().grow(1.0).min_h(0.0).child(plain).child(windowed));
    let root = if s.layered {
        el().w_full().h_full().child(el().absolute(0.0, 0.0).w_full().h_full()).child(body)
    } else {
        body
    };
    root.on_paste(|s: &mut App, _, _| s.pasted += 1)
}

/// A button and a row in each list.
const SHOWN: [&str; 3] = ["find", "plain-12", "row-12"];

/// Long enough for what left to be gone. The view stands still and whole in every frame of it.
fn settle(rt: &mut Runtime<App>, step: &str) {
    for frame in 0..40 {
        rt.frame(1.0 / 60.0);
        for e in rt.elements() {
            if e.key.as_deref().is_some_and(|k| SHOWN.contains(&k)) {
                assert_eq!((e.opacity, e.moving), (1.0, false), "{:?} in frame {frame} after {step}", e.key);
            }
        }
    }
}

/// The path, top edge and focus of what [`SHOWN`] names.
fn places(rt: &Runtime<App>) -> Vec<(String, f32, bool)> {
    let all = rt.elements();
    SHOWN.into_iter()
        .map(|key| {
            let e = all.iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("{key} is gone"));
            (e.path.clone(), e.rect[1], e.focused)
        })
        .collect()
}

#[test]
fn wrappers_that_come_and_go_leave_scroll_focus_and_root_handlers_alone() {
    type Switch = fn(&mut Runtime<App>, bool);
    let wrappers: [(&str, Switch); 3] = [
        ("an overlay", |rt, on| rt.update(move |s, _| s.toast = on)),
        ("the soft keyboard", |rt, on| { rt.set_keyboard_inset(if on { 120.0 } else { 0.0 }); }),
        ("resize edges", |rt, on| rt.set_server_resize_edges(on.then_some(Sides::ALL))),
    ];
    for (layered, wrapped) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut rt = Runtime::new(App { layered, ..App::default() }, view, (320.0, 400.0), Env::new(true, 1.0));
        if wrapped {
            for (_, switch) in &wrappers { switch(&mut rt, true); }
        }
        rt.frame(0.0);
        let (x, y) = rt.find("find").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.update(|_, tx| {
            tx.scroll_to_instant("plain", 0.0, 330.0);
            tx.scroll_to_instant("windowed", 0.0, 330.0);
        });
        for _ in 0..40 { rt.frame(1.0 / 60.0); }
        let before = places(&rt);
        assert_eq!((before[0].2, before[1].1, before[2].1), (true, 70.0, 70.0), "focused and scrolled");

        let mut pasted = 0;
        for on in [!wrapped, wrapped] {
            for (i, (name, switch)) in wrappers.iter().enumerate() {
                let step = format!("{name} {}, layered: {layered}, from the start: {wrapped}", if on { "came" } else { "went" });
                switch(&mut rt, on);
                settle(&mut rt, &step);
                let up = rt.elements().iter().filter(|e| wraps_view(e.key.as_deref())).count();
                assert_eq!(up, if on { i + 1 } else { wrappers.len() - i - 1 }, "wrappers after {step}");
                assert_eq!(places(&rt), before, "after {step}");
                rt.paste("text");
                rt.frame(1.0 / 60.0);
                pasted += 1;
                assert_eq!(rt.state.pasted, pasted, "the root hears a paste after {step}");
            }
        }
    }
}

/// Where and how opaque the elements `keys` names are, in each of the 40 frames after `change`.
fn frames<S: 'static>(rt: &mut Runtime<S>, keys: &[&str], change: impl FnOnce(&mut S)) -> Vec<Vec<(String, [f32; 4], f32)>> {
    rt.update(|s, _| change(s));
    (0..40)
        .map(|_| {
            rt.frame(1.0 / 60.0);
            rt.elements().into_iter()
                .filter_map(|e| e.key.filter(|k| keys.contains(&k.as_str())).map(|k| (k, e.rect, e.opacity)))
                .collect()
        })
        .collect()
}

/// The first overlay brings the wrapper along and the last one takes it away. Neither shows.
#[test]
fn an_only_overlay_comes_and_goes_as_one_among_others_does() {
    let play = |company: bool| {
        let mut rt = Runtime::new(App { company, ..App::default() }, view, (320.0, 400.0), Env::new(true, 1.0));
        rt.frame(0.0);
        [true, false].map(|on| frames(&mut rt, &["toast", "plain-toast"], |s| s.toast = on))
    };
    let alone = play(false);
    for (turn, frame) in [("in", &alone[0][1]), ("out", &alone[1][5])] {
        let [(_, slid, _), (_, still, faded)] = &frame[..] else { panic!("both on their way {turn}: {frame:?}") };
        assert!(slid[1] > still[1] && (0.01..0.99).contains(faded), "one slides {turn}, one fades: {frame:?}");
    }
    assert!(alone[1][39].is_empty());
    assert_eq!(alone, play(true));
}

#[test]
fn a_view_that_changes_its_root_does_so_alike_with_and_without_a_wrapper() {
    fn view(second: &bool, _: &mut Cx<bool>) -> El {
        col().key(if *second { "second" } else { "first" }).w_full().h_full()
    }
    let play = |wrapped: bool| {
        let mut rt = Runtime::new(false, view, (320.0, 400.0), Env::new(true, 1.0));
        rt.set_server_resize_edges(wrapped.then_some(Sides::NONE));
        rt.frame(0.0);
        frames(&mut rt, &["first", "second"], |second| *second = true)
    };
    assert_eq!(play(true), play(false));
}

/// The body leaves its siblings for the keyboard's wrapper but keeps its place among their paths,
/// so a key it shares with one of them must still be told apart.
#[test]
fn a_body_that_shares_its_key_with_a_layer_keeps_its_path_above_the_keyboard() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        el().w_full().h_full()
            .child(col().key("pane").w_full().h_full().child(el().key("inside").size(20.0, 20.0)))
            .child(el().key("pane").absolute(0.0, 0.0).w_full().h_full())
    }
    let mut rt = Runtime::new((), view, (320.0, 400.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let paths = |rt: &Runtime<()>| -> Vec<String> {
        rt.elements().into_iter().filter(|e| !wraps_view(e.key.as_deref())).map(|e| e.path).collect()
    };
    let before = paths(&rt);
    rt.set_keyboard_inset(120.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(paths(&rt), before);
}
