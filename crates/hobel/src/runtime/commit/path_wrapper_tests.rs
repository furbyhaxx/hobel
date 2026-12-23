//! Hobel's own wrappers around the app's view come and go. What they hold stays where it was.
use std::borrow::Cow;

use super::wraps_view;
use crate::titlebar::linux::Sides;
use crate::{Cx, El, Env, GrowthSpec, Runtime, ScrollSpec, col, el, row};

#[derive(Default)]
struct App {
    toast: bool,
    /// The body sits beside a full-window layer instead of being the root itself.
    layered: bool,
    pasted: usize,
}

/// A button, a plain list and a windowed one. Nothing above them has a key, so only their places
/// name them.
fn view(s: &App, cx: &mut Cx<App>) -> El {
    if s.toast {
        cx.push_overlay(el().key("toast").absolute(10.0, 300.0).size(80.0, 30.0));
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

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..4 { rt.frame(1.0 / 60.0); }
}

/// The path, top edge and focus of the button and of a row in each list.
fn places(rt: &Runtime<App>) -> Vec<(String, f32, bool)> {
    let all = rt.elements();
    ["find", "plain-12", "row-12"].into_iter()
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
    for layered in [false, true] {
        let mut rt = Runtime::new(App { layered, ..App::default() }, view, (320.0, 400.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let (x, y) = rt.find("find").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.update(|_, tx| {
            tx.scroll_to_instant("plain", 0.0, 330.0);
            tx.scroll_to_instant("windowed", 0.0, 330.0);
        });
        settle(&mut rt);
        let before = places(&rt);
        assert_eq!((before[0].2, before[1].1, before[2].1), (true, 70.0, 70.0), "focused and scrolled");

        let mut pasted = 0;
        for on in [true, false] {
            for (i, (name, switch)) in wrappers.iter().enumerate() {
                switch(&mut rt, on);
                settle(&mut rt);
                let step = format!("{name} {}, layered: {layered}", if on { "came" } else { "went" });
                let up = rt.elements().iter().filter(|e| wraps_view(e.key.as_deref()) && !e.exiting).count();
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
