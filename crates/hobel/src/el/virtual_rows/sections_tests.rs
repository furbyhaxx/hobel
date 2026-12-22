use std::cell::RefCell;

use super::{ScrollSection, Sections};
use crate::{Cx, El, Env, GrowthSpec, Runtime, ScrollSpec, col, el};

#[test]
fn half_open_runs_match_flat_indices_even_at_empty_boundaries() {
    for counts in [
        vec![],
        vec![0, 0],
        vec![0, 2, 0, 3, 1, 0],
        vec![1, 100_000, 0, 1],
    ] {
        let sections = Sections::new(counts.iter().enumerate().map(|(n, &count)| {
            ScrollSection::rows(count, move |_: &(), _| n.to_string().into(), |_, _| el())
        }));
        let mut global = 0;
        for (n, count) in counts.into_iter().enumerate() {
            for expected_local in 0..count {
                let (section, local) = sections.locate(global);
                assert_eq!(local, expected_local);
                assert_eq!((section.key)(&(), local), n.to_string());
                global += 1;
            }
        }
        assert_eq!(sections.count, global);
    }
}

#[test]
#[should_panic(expected = "virtual section row count overflow")]
fn rejects_unaddressable_sequence() {
    Sections::new([
        ScrollSection::rows(usize::MAX, |_: &(), _| "a".into(), |_, _| el()),
        ScrollSection::block("end", |_| el()),
    ]);
}

#[derive(Default)]
struct Feed {
    built: RefCell<Vec<usize>>,
    end_built: std::cell::Cell<bool>,
}

fn view(_: &Feed, _: &mut Cx<Feed>) -> El {
    let rows = col()
        .key("rows")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_sections(
            40.0,
            [
                ScrollSection::block("start", |_: &Feed| el().w_full().h(72.0)),
                ScrollSection::rows(0, |_, _| unreachable!(), |_, _| unreachable!()),
                ScrollSection::rows(
                    100_000,
                    |_: &Feed, i| format!("post-{i}").into(),
                    |s, i| {
                        s.built.borrow_mut().push(i);
                        el().w_full().h(if i % 2 == 0 { 32.0 } else { 48.0 })
                    },
                ),
                ScrollSection::block("end", |s: &Feed| {
                    s.end_built.set(true);
                    el().w_full().h(64.0)
                }),
            ],
        );
    col()
        .key("feed")
        .w_full()
        .h_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(rows)
}

#[test]
fn mixed_feed_measures_blocks_and_reveals_footer_without_building_middle() {
    let mut rt = Runtime::new(Feed::default(), view, (320.0, 400.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let shown = |rt: &Runtime<Feed>, key: &str| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key) && e.visible[3] > 0.0)
            .unwrap()
            .rect
    };
    let header = shown(&rt, "start");
    assert_eq!(header[3], 72.0);
    assert_eq!(shown(&rt, "post-0")[1], header[1] + header[3]);
    assert!(!rt.state.end_built.get());
    let empty = rt.section_geometry("rows", 1).unwrap();
    assert_eq!(empty.mounted_range, 0..0);
    assert_eq!(
        (
            empty.scroll_extent,
            empty.visible_extent,
            empty.cache_extent
        ),
        (0.0, 0.0, 0.0)
    );
    let run = rt.section_geometry("rows", 2).unwrap();
    assert_eq!(run.visible_extent, 328.0);
    assert!(run.mounted_range.contains(&0));
    assert!(run.cache_extent >= run.visible_extent);
    assert_eq!(rt.section_geometry("rows", 3).unwrap().cache_extent, 0.0);
    assert!(rt.section_geometry("rows", 4).is_none());
    assert!(rt.section_geometry("feed", 0).is_none());
    assert!(
        !rt.state.end_built.get(),
        "geometry must not invoke builders"
    );
    rt.update(|_, tx| tx.scroll_into_view("end"));
    for _ in 0..3 {
        rt.frame(1.0 / 120.0);
    }
    assert_eq!(shown(&rt, "end")[3], 64.0);
    assert!(
        rt.state
            .built
            .borrow()
            .iter()
            .all(|i| !(100..99_900).contains(i))
    );
    assert!(rt.elements().len() <= 200);
}

#[test]
fn grid_preserves_item_keys_and_explicit_positions_in_a_partial_row() {
    let grid = ScrollSection::grid(
        "tiles",
        5,
        3,
        48.0,
        |ids: &[String; 5], i| ids[i].as_str().into(),
        |_, _| el().role("listitem").position_in_set(7, 42),
    );
    let mut ids = ["a", "b", "c", "d", "e"].map(String::from);
    assert_eq!(grid.count, 2);
    assert_eq!((grid.key)(&ids, 1), "tiles:row:1");
    let last = (grid.build)(&ids, 1);
    assert_eq!(last.children.len(), 2);
    assert_eq!(last.children[0].key.as_deref(), Some("d"));
    assert_eq!(
        last.children[0].cold.a11y.more.as_ref().unwrap().set,
        Some((7, 42))
    );
    ids.swap(3, 4);
    let reordered = (grid.build)(&ids, 1);
    assert_eq!(reordered.children[1].key.as_deref(), Some("d"));
}

#[test]
fn grid_and_sticky_header_share_a_bounded_window_with_a_long_list() {
    fn gallery(_: &Feed, _: &mut Cx<Feed>) -> El {
        let rows = col()
            .key("sections")
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_sections(
                40.0,
                [
                    ScrollSection::block("intro", |_: &Feed| el().w_full().h(40.0)),
                    ScrollSection::grid(
                        "empty",
                        0,
                        3,
                        40.0,
                        |_: &Feed, _| unreachable!(),
                        |_, _| unreachable!(),
                    ),
                    ScrollSection::sticky_header("photos", |_: &Feed| el().w_full().h(32.0)),
                    ScrollSection::grid(
                        "tiles",
                        10_000,
                        3,
                        40.0,
                        |_: &Feed, i| format!("tile-{i}").into(),
                        |s: &Feed, i| {
                            s.built.borrow_mut().push(i);
                            el().role("listitem").w_full().h(40.0)
                        },
                    ),
                    ScrollSection::rows(
                        100_000,
                        |_: &Feed, i| format!("item-{i}").into(),
                        |_: &Feed, i| el().w_full().h(if i % 2 == 0 { 32.0 } else { 48.0 }),
                    ),
                    ScrollSection::block("footer", |_: &Feed| el().w_full().h(60.0)),
                ],
            );
        col()
            .key("viewport")
            .w_full()
            .h_full()
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(rows)
    }

    let mut rt = Runtime::new(
        Feed::default(),
        gallery,
        (300.0, 240.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    assert!(rt.state.built.borrow().iter().all(|&i| i < 150));
    rt.update(|_, tx| tx.scroll_into_view("tiles:row:3333"));
    for _ in 0..3 {
        rt.frame(1.0 / 120.0);
    }
    let elements = rt.elements();
    let find = |key: &str| {
        elements
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap()
    };
    assert_eq!(find("photos").rect[1], 0.0);
    let pinned = rt.section_geometry("sections", 2).unwrap();
    assert_eq!(pinned.mounted_range, 0..1);
    assert_eq!(pinned.visible_extent, 32.0);
    let grid = rt.section_geometry("sections", 3).unwrap();
    assert_eq!(grid.overlap, 32.0);
    assert!(grid.mounted_range.contains(&3333));
    assert!(grid.visible_extent <= 208.0);
    let last = find("tile-9999");
    assert!(last.visible[3] > 0.0);
    assert_eq!(last.rect[2], 100.0);
    assert_eq!(last.rect[0], find("tile-9996").rect[0]);
    assert!(elements.len() <= 200);
    assert!(
        rt.state
            .built
            .borrow()
            .iter()
            .all(|&i| i < 150 || (9850..10_000).contains(&i))
    );

    let tree = rt.accessibility_json();
    assert_eq!(by_key(&tree, "tile-9999").unwrap()["position"], 10_000);
    assert_eq!(by_key(&tree, "tiles:row:3333").unwrap()["setSize"], 10_000);
}

fn by_key<'a>(node: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|child| by_key(child, key))
}

#[test]
fn mixed_list_positions_ignore_non_rows_and_keep_offscreen_items_in_the_count() {
    fn list(_: &(), _: &mut Cx<()>) -> El {
        let stack = col()
            .key("list")
            .role("list")
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_sections(
                32.0,
                [
                    ScrollSection::block("intro", |_: &()| el().role("heading").h(32.0)),
                    ScrollSection::rows(
                        2,
                        |_: &(), i| format!("first-{i}").into(),
                        |_, _| el().role("listitem").h(32.0),
                    ),
                    ScrollSection::grid(
                        "photos",
                        3,
                        3,
                        32.0,
                        |_: &(), i| format!("photo-{i}").into(),
                        |_, _| el().role("listitem").h(32.0),
                    ),
                    ScrollSection::sticky_header("heading", |_: &()| el().role("heading").h(32.0)),
                    ScrollSection::rows(
                        500,
                        |_: &(), i| format!("second-{i}").into(),
                        |_, _| el().role("listitem").h(32.0),
                    ),
                ],
            );
        col()
            .w_full()
            .h_full()
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(stack)
    }
    let mut rt = Runtime::new((), list, (320.0, 300.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let tree = rt.accessibility_json();
    assert_eq!(by_key(&tree, "list").unwrap()["setSize"], 502);
    assert_eq!(by_key(&tree, "first-0").unwrap()["position"], 1);
    assert_eq!(by_key(&tree, "second-0").unwrap()["position"], 3);
    assert!(by_key(&tree, "second-499").is_none());
    assert!(by_key(&tree, "heading").unwrap()["position"].is_null());
}

#[test]
fn measured_block_change_and_same_length_reorder_preserve_reader_key_and_pixel() {
    struct Page {
        height: f32,
        keys: Vec<String>,
    }
    fn page(s: &Page, _: &mut Cx<Page>) -> El {
        let stack = col()
            .key("list")
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_sections(
                40.0,
                [
                    ScrollSection::block("banner", |s: &Page| el().w_full().h(s.height)),
                    ScrollSection::rows(
                        s.keys.len(),
                        |s: &Page, i| s.keys[i].as_str().into(),
                        |_, _| el().w_full().h(40.0),
                    ),
                ],
            );
        col()
            .key("viewport")
            .w_full()
            .h_full()
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(stack)
    }
    let mut rt = Runtime::new(
        Page {
            height: 40.0,
            keys: (0..300).map(|i| format!("id-{i}")).collect(),
        },
        page,
        (320.0, 320.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt.update(|_, tx| tx.scroll_to_instant("viewport", 0.0, 130.0));
    rt.frame(1.0 / 120.0);
    let top = |rt: &Runtime<Page>| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("id-2"))
            .unwrap()
            .rect[1]
    };
    let before = top(&rt);
    assert_eq!(before, -10.0);
    rt.update(|s, tx| {
        tx.instant();
        s.height = 96.0;
    });
    rt.frame(1.0 / 120.0);
    assert_eq!(top(&rt), before);
    rt.update(|s, tx| {
        tx.instant();
        s.keys.swap(2, 4);
    });
    rt.frame(1.0 / 120.0);
    assert_eq!(top(&rt), before);
}
