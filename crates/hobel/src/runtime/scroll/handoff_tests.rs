use super::*;
use crate::{ScrollSpec, col, el};

fn nested(enabled: bool) -> (Runtime<bool>, NodeId, NodeId) {
    fn page(enabled: &bool, _: &mut Cx<bool>) -> El {
        let list = col()
            .key("list")
            .size(200.0, 200.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(el().size(200.0, 600.0).fill(crate::Color::WHITE));
        col()
            .key("page")
            .size(200.0, 200.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(
                col()
                    .w_full()
                    .child(el().size(200.0, 60.0))
                    .child(if *enabled {
                        list.coordinated_scroll()
                    } else {
                        list
                    }),
            )
    }
    let mut rt = Runtime::new(enabled, page, (200.0, 200.0), Env::default());
    rt.frame(0.0);
    let id = |key: &str| {
        rt.tree
            .nodes
            .iter()
            .find(|n| n.key.as_deref() == Some(key))
            .unwrap()
            .id
    };
    let (outer, inner) = (id("page"), id("list"));
    assert_eq!(
        (rt.scroll.scrolls[&outer].max, rt.scroll.scrolls[&inner].max),
        (60.0, 400.0)
    );
    (rt, outer, inner)
}

#[test]
fn wheel_consumes_distance_once_across_the_boundary_in_both_directions() {
    let (mut rt, outer, inner) = nested(true);
    for (dy, expected) in [
        (-90.0, (60.0, 30.0)),
        (45.0, (45.0, 0.0)),
        (-500.0, (60.0, 400.0)),
        (600.0, (0.0, 0.0)),
    ] {
        rt.wheel(100.0, 125.0, dy);
        rt.frame(1.0 / 120.0);
        assert_eq!(
            (
                rt.scroll.scrolls[&outer].offset,
                rt.scroll.scrolls[&inner].offset
            ),
            expected
        );
    }
    let (mut rt, outer, inner) = nested(false);
    rt.wheel(100.0, 125.0, -90.0);
    assert_eq!(
        (
            rt.scroll.scrolls[&outer].offset,
            rt.scroll.scrolls[&inner].offset
        ),
        (0.0, 90.0)
    );
}

#[test]
fn pan_rebases_absolute_travel_and_drops_late_moves_after_cancel() {
    let (mut rt, outer, inner) = nested(true);
    let id = rt.touch_scroll_start(100.0, 125.0);
    assert_eq!(id, Some(inner));
    rt.touch_scroll_pan(100.0, 125.0, false, id);
    for (d, expected) in [
        (-30.0, (30.0, 0.0)),
        (-80.0, (60.0, 20.0)),
        (-80.0, (60.0, 20.0)),
        (-10.0, (10.0, 0.0)),
        (100.0, (0.0, 0.0)),
        (95.0, (5.0, 0.0)),
    ] {
        rt.touch_scroll_move(inner, d);
        assert_eq!(
            (
                rt.scroll.scrolls[&outer].offset,
                rt.scroll.scrolls[&inner].offset
            ),
            expected
        );
    }
    rt.touch_scroll_end(None, 0.0);
    rt.touch_scroll_move(inner, -400.0);
    rt.frame(1.0 / 120.0);
    assert_eq!(
        (
            rt.scroll.scrolls[&outer].offset,
            rt.scroll.scrolls[&inner].offset
        ),
        (5.0, 0.0)
    );
    assert!(rt.pointer.touch_scroll().is_none());
}

#[test]
fn reverse_fling_reveals_the_header_even_at_the_inner_start() {
    let (mut rt, outer, inner) = nested(true);
    let id = rt.touch_scroll_start(100.0, 125.0);
    rt.touch_scroll_pan(100.0, 125.0, false, id);
    rt.touch_scroll_move(inner, -60.0);
    rt.touch_scroll_end(id, 2000.0);
    rt.frame(0.016);
    assert!(rt.scroll.scrolls[&outer].offset < 60.0);
    for _ in 0..8 {
        rt.frame(0.016);
    }
    assert_eq!(
        (
            rt.scroll.scrolls[&outer].offset,
            rt.scroll.scrolls[&inner].offset
        ),
        (0.0, 0.0)
    );
    assert!(rt.pointer.touch_scroll().is_none());
}
