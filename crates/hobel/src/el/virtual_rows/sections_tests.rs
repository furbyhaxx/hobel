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
