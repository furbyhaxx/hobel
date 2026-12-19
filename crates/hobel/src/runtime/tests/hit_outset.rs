//! `El::hit_outset`: where the pointer and a finger reach past an element's box, and what takes
//! the points it shares with others.

use crate::{Cx, Drag, El, Env, Phase, Runtime, ScrollSpec, TouchPhase, col, el};

#[derive(Default)]
struct S {
    log: Vec<&'static str>,
    hover: Vec<bool>,
    drags: Vec<Phase>,
    secondary: usize,
}

fn rt_of(view: fn(&S, &mut Cx<S>) -> El) -> Runtime<S> {
    let mut rt = Runtime::new(S::default(), view, (400.0, 300.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn tap(rt: &mut Runtime<S>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

/// What a tap at `(x, y)` pressed.
fn pressed_at(rt: &mut Runtime<S>, x: f32, y: f32) -> Option<&'static str> {
    rt.state.log.clear();
    tap(rt, x, y);
    rt.state.log.last().copied()
}

fn button(key: &'static str) -> El {
    el().key(key).role("button").label(key).on_press(move |s: &mut S| s.log.push(key))
}

fn icon_view(_: &S, _: &mut Cx<S>) -> El {
    el().size(400.0, 300.0).child(button("icon").absolute(100.0, 100.0).size(20.0, 20.0).hit_outset(12.0))
}

#[test]
fn a_press_in_the_outset_hits_and_one_just_beyond_it_does_not() {
    let mut rt = rt_of(icon_view);
    // The box is 100..120 on both axes, the hit area 88..132.
    for (x, y) in [(110.0, 110.0), (88.5, 110.0), (110.0, 88.5), (131.5, 110.0), (110.0, 131.5), (89.0, 89.0), (131.0, 131.0)] {
        assert_eq!(pressed_at(&mut rt, x, y), Some("icon"), "({x}, {y}) is inside the hit area");
    }
    for (x, y) in [(87.5, 110.0), (110.0, 87.5), (132.5, 110.0), (110.0, 132.5), (87.5, 87.5), (132.5, 132.5)] {
        assert_eq!(pressed_at(&mut rt, x, y), None, "({x}, {y}) is outside it");
    }
}

#[test]
fn the_outset_changes_neither_layout_nor_what_is_drawn() {
    fn without(_: &S, _: &mut Cx<S>) -> El {
        el().size(400.0, 300.0).child(
            col().absolute(60.0, 60.0).gap(6.0)
                .child(button("a").size(20.0, 20.0).fill(crate::Color::WHITE).radius(4.0).hover_fill(crate::Color::BLACK))
                .child(button("b").size(20.0, 20.0).fill(crate::Color::WHITE).radius(4.0)),
        )
    }
    fn with(_: &S, _: &mut Cx<S>) -> El {
        el().size(400.0, 300.0).child(
            col().absolute(60.0, 60.0).gap(6.0)
                .child(button("a").size(20.0, 20.0).fill(crate::Color::WHITE).radius(4.0).hover_fill(crate::Color::BLACK).hit_outset(12.0))
                .child(button("b").size(20.0, 20.0).fill(crate::Color::WHITE).radius(4.0).hit_outset_sides(3.0, 0.0, 9.0, 40.0)),
        )
    }
    let (mut plain, mut wide) = (rt_of(without), rt_of(with));
    for rt in [&mut plain, &mut wide] {
        rt.pointer_move(70.0, 70.0);
        rt.frame(1.0);
    }
    let rects = |rt: &Runtime<S>| rt.elements().into_iter().map(|e| (e.path, e.rect)).collect::<Vec<_>>();
    assert_eq!(rects(&plain), rects(&wide), "no element moves or changes size");
    let bytes = |rt: &Runtime<S>| rt.instances.iter().flat_map(|q| bytemuck::bytes_of(q).to_vec()).collect::<Vec<u8>>();
    assert!(!rt_instances_empty(&plain));
    assert_eq!(bytes(&plain), bytes(&wide), "the draw list is the same, hover fill included");
}

fn rt_instances_empty(rt: &Runtime<S>) -> bool {
    rt.instances.is_empty()
}

#[test]
fn each_side_has_its_own_width() {
    fn view(_: &S, _: &mut Cx<S>) -> El {
        el().size(400.0, 300.0).child(button("row").absolute(100.0, 100.0).size(80.0, 28.0).hit_outset_sides(0.0, 8.0, 4.0, 8.0))
    }
    let mut rt = rt_of(view);
    assert_eq!(pressed_at(&mut rt, 140.0, 93.0), Some("row"), "8 above");
    assert_eq!(pressed_at(&mut rt, 140.0, 135.0), Some("row"), "8 below");
    assert_eq!(pressed_at(&mut rt, 183.0, 114.0), Some("row"), "4 right");
    assert_eq!(pressed_at(&mut rt, 140.0, 91.0), None);
    assert_eq!(pressed_at(&mut rt, 99.0, 114.0), None, "none on the left");
    assert_eq!(pressed_at(&mut rt, 185.0, 114.0), None);
}

#[test]
fn nothing_negative_or_not_a_number_widens_it() {
    fn view(_: &S, _: &mut Cx<S>) -> El {
        el().size(400.0, 300.0).child(button("icon").absolute(100.0, 100.0).size(20.0, 20.0).hit_outset_sides(-5.0, f32::NAN, f32::INFINITY, 2.0))
    }
    let mut rt = rt_of(view);
    assert_eq!(pressed_at(&mut rt, 98.0, 110.0), None);
    assert_eq!(pressed_at(&mut rt, 110.0, 98.0), None);
    assert_eq!(pressed_at(&mut rt, 125.0, 110.0), None);
    assert_eq!(pressed_at(&mut rt, 110.0, 121.0), Some("icon"));
}

#[test]
fn hover_follows_the_outset() {
    fn view(_: &S, _: &mut Cx<S>) -> El {
        el().size(400.0, 300.0).child(
            button("icon").absolute(100.0, 100.0).size(20.0, 20.0).hit_outset(12.0)
                .on_hover_change(|s: &mut S, inside, _| s.hover.push(inside)),
        )
    }
    let mut rt = rt_of(view);
    rt.pointer_move(50.0, 50.0);
    rt.frame(0.0);
    rt.pointer_move(92.0, 110.0);
    rt.frame(0.0);
    assert_eq!(rt.state.hover, [true], "entered in the outset");
    rt.pointer_move(128.0, 128.0);
    rt.frame(0.0);
    assert_eq!(rt.state.hover, [true], "moving through it leaves nothing");
    rt.pointer_move(140.0, 140.0);
    rt.frame(0.0);
    assert_eq!(rt.state.hover, [true, false], "left it");
}

#[test]
fn a_press_that_starts_in_the_outset_stays_pressed_while_it_moves_there() {
    let mut rt = rt_of(icon_view);
    rt.pointer_move(91.0, 110.0);
    rt.pointer_down(91.0, 110.0);
    rt.frame(0.0);
    rt.pointer_move(93.0, 112.0);
    rt.frame(0.0);
    rt.pointer_up(93.0, 112.0);
    rt.frame(0.0);
    assert_eq!(rt.state.log, ["icon"]);
    // Sliding out of the hit area before lifting cancels it, as sliding off a box does.
    rt.state.log.clear();
    rt.pointer_move(91.0, 110.0);
    rt.pointer_down(91.0, 110.0);
    rt.frame(0.0);
    rt.pointer_move(60.0, 110.0);
    rt.frame(0.0);
    rt.pointer_up(60.0, 110.0);
    rt.frame(0.0);
    assert!(rt.state.log.is_empty());
}

#[test]
fn a_drag_starts_from_the_outset() {
    fn view(_: &S, _: &mut Cx<S>) -> El {
        el().size(400.0, 300.0).child(
            el().key("handle").absolute(100.0, 100.0).size(20.0, 20.0).hit_outset(12.0)
                .on_drag(|s: &mut S, d: &mut Drag, _| s.drags.push(d.phase)),
        )
    }
    let mut rt = rt_of(view);
    rt.pointer_move(92.0, 110.0);
    rt.pointer_down(92.0, 110.0);
    rt.frame(0.0);
    for k in 1..=5 {
        rt.pointer_move(92.0 + 8.0 * k as f32, 110.0);
        rt.frame(0.0);
    }
    rt.pointer_up(132.0, 110.0);
    rt.frame(0.0);
    assert_eq!(rt.state.drags.first(), Some(&Phase::Down));
    assert!(rt.state.drags.contains(&Phase::Move));
    assert_eq!(rt.state.drags.last(), Some(&Phase::Up));
}

#[test]
fn a_finger_taps_and_holds_in_the_outset() {
    fn view(_: &S, _: &mut Cx<S>) -> El {
        el().size(400.0, 300.0).child(
            button("icon").absolute(100.0, 100.0).size(20.0, 20.0).hit_outset(12.0)
                .on_secondary_press(|s: &mut S, _, _| s.secondary += 1),
        )
    }
    let mut rt = rt_of(view);
    rt.touch(1, TouchPhase::Started, 92.0, 128.0, 0.0);
    rt.touch(1, TouchPhase::Ended, 92.0, 128.0, 0.05);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.log, ["icon"], "a tap");
    assert_eq!(rt.state.secondary, 0);
    rt.touch(2, TouchPhase::Started, 92.0, 128.0, 1.0);
    rt.frame(0.7);
    rt.touch(2, TouchPhase::Ended, 92.0, 128.0, 1.8);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.secondary, 1, "a long press");
    rt.touch(3, TouchPhase::Started, 80.0, 128.0, 2.0);
    rt.touch(3, TouchPhase::Ended, 80.0, 128.0, 2.05);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.log, ["icon"], "a finger beyond the hit area taps nothing");
}

#[test]
fn it_reaches_past_the_parent_but_not_past_a_clip_or_scroll_viewport() {
    fn view(_: &S, _: &mut Cx<S>) -> El {
        let icon = |key: &'static str| button(key).size(20.0, 20.0).hit_outset(12.0);
        el().size(400.0, 300.0)
            // No clip: the parent's own edge (100) stops nothing.
            .child(col().absolute(100.0, 20.0).size(60.0, 60.0).child(icon("loose")))
            // A clipping parent: its visible area is 220..280 on both axes.
            .child(col().absolute(220.0, 20.0).size(60.0, 60.0).clip_soft(0.0).child(icon("clipped")))
            // A scroll viewport clips its content too.
            .child(
                col().absolute(20.0, 140.0).size(100.0, 100.0).scroll(ScrollSpec { stick_bottom: false })
                    .padding(10.0).child(icon("scrolled")),
            )
    }
    let mut rt = rt_of(view);
    assert_eq!(pressed_at(&mut rt, 94.0, 30.0), Some("loose"), "left of its parent");
    assert_eq!(pressed_at(&mut rt, 222.0, 30.0), Some("clipped"), "in the ring and in the clip");
    assert_eq!(pressed_at(&mut rt, 214.0, 30.0), None, "in the ring, beyond the clip");
    assert_eq!(pressed_at(&mut rt, 230.0, 14.0), None, "in the ring above the clip");
    assert_eq!(pressed_at(&mut rt, 28.0, 150.0), Some("scrolled"), "in the ring and in the viewport");
    assert_eq!(pressed_at(&mut rt, 17.0, 150.0), None, "in the ring, beyond the viewport");
    assert_eq!(pressed_at(&mut rt, 30.0, 137.0), None, "in the ring above the viewport");
}

#[test]
fn an_element_scrolled_out_of_view_leaves_no_hit_area_behind() {
    fn view(_: &S, _: &mut Cx<S>) -> El {
        el().size(400.0, 300.0).child(
            col().key("list").absolute(0.0, 100.0).size(200.0, 100.0).scroll(ScrollSpec { stick_bottom: false }).children(
                (0..12).map(|k| el().key(format!("row{k}")).w_full().h(40.0).child(
                    button("icon").absolute(10.0, 10.0).size(20.0, 20.0).hit_outset(12.0),
                )),
            ),
        )
    }
    let mut rt = rt_of(view);
    // Row 0 draws at 100..140 and its icon at 110..130; the viewport's top edge is 100.
    assert_eq!(pressed_at(&mut rt, 2.0, 120.0), Some("icon"), "left ring, inside the viewport");
    // Row 0 up 25: its icon is at 85..105, partly in view, and its area reaches to 117.
    rt.update(|_, tx| tx.scroll_to_instant("list", 0.0, 25.0));
    rt.frame(1.0 / 60.0);
    assert_eq!(pressed_at(&mut rt, 20.0, 106.0), Some("icon"), "below the visible part of the icon");
    // Row 0 up 35: its icon is at 75..95, wholly above the viewport, and its area still
    // reaches down to 107, where it is in view. It takes nothing there.
    rt.update(|_, tx| tx.scroll_to_instant("list", 0.0, 35.0));
    rt.frame(1.0 / 60.0);
    assert_eq!(pressed_at(&mut rt, 20.0, 102.0), None);
    // Row 1 (105..145) has its icon at 115..135: its area starts at 103.
    assert_eq!(pressed_at(&mut rt, 20.0, 104.0), Some("icon"));
}

#[test]
fn an_other_elements_own_box_wins_whatever_its_order_and_an_ancestors_does_not() {
    fn view(_: &S, _: &mut Cx<S>) -> El {
        el().size(400.0, 300.0)
            // Before the icon, so by order alone the icon's area would take its right edge.
            .child(button("early").absolute(70.0, 90.0).size(24.0, 40.0))
            .child(button("icon").absolute(100.0, 100.0).size(20.0, 20.0).hit_outset(12.0))
            // After it.
            .child(button("late").absolute(126.0, 90.0).size(40.0, 40.0))
            // A pressable row holding a control: the control's reach goes over the row.
            .child(
                col().key("card").absolute(20.0, 200.0).size(200.0, 80.0).on_press(|s: &mut S| s.log.push("card"))
                    .child(button("copy").absolute(10.0, 50.0).size(20.0, 20.0).hit_outset(8.0)),
            )
    }
    let mut rt = rt_of(view);
    assert_eq!(pressed_at(&mut rt, 90.0, 110.0), Some("early"), "its box (70..94) is under the icon's area");
    assert_eq!(pressed_at(&mut rt, 96.0, 110.0), Some("icon"), "past it");
    assert_eq!(pressed_at(&mut rt, 128.0, 110.0), Some("late"), "its box is over the icon's area");
    assert_eq!(pressed_at(&mut rt, 124.0, 110.0), Some("icon"), "past it");
    assert_eq!(pressed_at(&mut rt, 26.0, 255.0), Some("copy"), "in the control's reach, inside the card");
    assert_eq!(pressed_at(&mut rt, 26.0, 210.0), Some("card"), "elsewhere in the card");
    assert_eq!(pressed_at(&mut rt, 62.0, 255.0), Some("card"), "beyond the reach");
}

#[test]
fn two_overlapping_outsets_go_to_the_one_painted_last_and_neither_takes_the_others_box() {
    fn view(_: &S, _: &mut Cx<S>) -> El {
        el().size(400.0, 300.0)
            .child(button("a").absolute(100.0, 100.0).size(20.0, 20.0).hit_outset(12.0))
            .child(button("b").absolute(124.0, 100.0).size(20.0, 20.0).hit_outset(12.0))
    }
    let mut rt = rt_of(view);
    assert_eq!(pressed_at(&mut rt, 122.0, 110.0), Some("b"), "in the gap both reach, the later one wins");
    assert_eq!(pressed_at(&mut rt, 115.0, 110.0), Some("a"), "inside a's box, b's reach is under it");
    assert_eq!(pressed_at(&mut rt, 129.0, 110.0), Some("b"));
    assert_eq!(pressed_at(&mut rt, 90.0, 110.0), Some("a"));
    assert_eq!(pressed_at(&mut rt, 150.0, 110.0), Some("b"));
}

#[test]
fn what_is_painted_above_takes_the_outset_area_too() {
    fn view(_: &S, _: &mut Cx<S>) -> El {
        el().size(400.0, 300.0)
            .child(button("icon").absolute(100.0, 100.0).size(20.0, 20.0).hit_outset(12.0))
            .child(el().key("cover").absolute(120.0, 80.0).size(40.0, 60.0).on_press(|s: &mut S| s.log.push("cover")).raise())
    }
    let mut rt = rt_of(view);
    assert_eq!(pressed_at(&mut rt, 125.0, 110.0), Some("cover"));
    assert_eq!(pressed_at(&mut rt, 95.0, 110.0), Some("icon"));
}

#[test]
fn an_element_that_is_hidden_inert_or_unmounted_has_no_hit_area() {
    #[derive(Default)]
    struct T {
        log: Vec<&'static str>,
        mode: u8,
    }
    fn view(s: &T, _: &mut Cx<T>) -> El {
        let icon = || el().key("icon").role("button").label("icon").absolute(100.0, 100.0).size(20.0, 20.0).hit_outset(12.0)
            .on_press(|s: &mut T| s.log.push("icon"));
        let icon = match s.mode {
            1 => icon().opacity(0.0),
            2 => icon().inert(),
            _ => icon(),
        };
        let root = el().size(400.0, 300.0);
        if s.mode == 3 { root } else { root.child(icon) }
    }
    let mut rt = Runtime::new(T::default(), view, (400.0, 300.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let presses = |rt: &mut Runtime<T>, x: f32, y: f32| {
        rt.state.log.clear();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0);
        rt.state.log.len()
    };
    assert_eq!(presses(&mut rt, 92.0, 110.0), 1, "the same press hits an ordinary icon");
    for mode in 1..=3 {
        rt.update(move |s, _| s.mode = mode);
        rt.frame(1.0);
        assert_eq!(presses(&mut rt, 92.0, 110.0), 0, "mode {mode}: nothing in the outset");
        assert_eq!(presses(&mut rt, 110.0, 110.0), 0, "mode {mode}: nothing in the box either");
    }
}

#[test]
fn the_outset_scales_with_the_element() {
    fn view(_: &S, _: &mut Cx<S>) -> El {
        el().size(400.0, 300.0).child(
            col().absolute(100.0, 100.0).size(20.0, 20.0)
                .child(button("icon").size(20.0, 20.0).hit_outset(10.0).scale(2.0)),
        )
    }
    let mut rt = rt_of(view);
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let icon = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("icon")).unwrap();
    let [x, y, w, h] = icon.rect;
    assert!((w - 40.0).abs() < 0.5 && (h - 40.0).abs() < 0.5, "drawn twice as big: {:?}", icon.rect);
    // 10 layout points of outset are 20 drawn.
    assert_eq!(pressed_at(&mut rt, x - 18.0, y + h / 2.0), Some("icon"));
    assert_eq!(pressed_at(&mut rt, x - 22.0, y + h / 2.0), None);
}

/// A list the paint reuse copies and shifts rows of while it scrolls, each row with an icon.
#[test]
fn scrolling_a_list_of_icons_keeps_each_hit_area_with_its_row() {
    fn view(_: &S, _: &mut Cx<S>) -> El {
        col().key("list").size(400.0, 300.0).scroll(ScrollSpec { stick_bottom: false }).children((0..40).map(|k| {
            el().key(format!("row{k}")).w_full().h(48.0).child(
                el().key(format!("icon{k}")).role("button").label("icon").absolute(200.0, 14.0).size(20.0, 20.0).hit_outset(10.0)
                    .on_press(move |s: &mut S| s.log.push(ICONS[k])),
            )
        }))
    }
    const ICONS: [&str; 40] = [
        "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23",
        "24", "25", "26", "27", "28", "29", "30", "31", "32", "33", "34", "35", "36", "37", "38", "39",
    ];
    let mut rt = rt_of(view);
    for step in 0..6 {
        rt.update(move |_, tx| tx.scroll_to_instant("list", 0.0, 37.0 + 53.0 * step as f32));
        for _ in 0..4 {
            rt.frame(1.0 / 60.0);
        }
        // Every icon the viewport shows takes a press in the 10 points left of it.
        for e in rt.elements() {
            let Some(k) = e.key.as_deref().and_then(|key| key.strip_prefix("icon")).and_then(|k| k.parse::<usize>().ok()) else { continue };
            let [x, y, _, h] = e.rect;
            if y < 12.0 || y + h > 288.0 {
                continue;
            }
            assert_eq!(pressed_at(&mut rt, x - 6.0, y + h / 2.0), Some(ICONS[k]), "step {step}, icon {k} at {:?}", e.rect);
        }
    }
}
