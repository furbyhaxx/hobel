//! `El::hit_outset` areas through paint reuse: a subtree the paint copies, or copies shifted by a
//! scroll, brings its elements' areas along as a fresh paint makes them.

use crate::{Color, Cx, El, Env, Runtime, ScrollSpec, col, el, memo, row};

const ROWS: usize = 24;

fn icon(i: usize) -> El {
    el().key(format!("icon-{i}")).role("button").label("icon").absolute(30.25, 10.5).size(20.0, 20.0).hit_outset_sides(12.0, 8.0, 6.0, 10.0)
        .fill(Color::WHITE).on_press(|_: &mut u32| {})
}

fn row_of(i: usize) -> El {
    row().key(format!("row-{i}")).w_full().h(40.0).fill(Color { r: 0.14, g: 0.15, b: 0.18, a: 1.0 }).child(icon(i))
}

/// Rows the view builds again on every update.
fn plain(_: &u32, _: &mut Cx<u32>) -> El {
    col().key("scroll").size(240.0, 200.0).scroll(ScrollSpec { stick_bottom: false }).children((0..ROWS).map(row_of))
}

/// The same rows, each a memo the paint keeps while another element of the window changes.
fn memoed(note: &u32, _: &mut Cx<u32>) -> El {
    let rows = col().key("scroll").w_full().h(200.0).scroll(ScrollSpec { stick_bottom: false })
        .children((0..ROWS).map(|i| memo(format!("m{i}"), 0u32, move || row_of(i))));
    col().size(240.0, 260.0).child(rows).child(el().key("note").size(10.0 + *note as f32, 10.0).fill(Color::WHITE))
}

fn same_outsets<S: 'static>(copy: &Runtime<S>, fresh: &Runtime<S>, label: &str) {
    let (a, b) = (&copy.hit.outset_hits, &fresh.hit.outset_hits);
    assert_eq!(a.len(), b.len(), "{label}: outset area count differs");
    let near = |x: [f32; 4], y: [f32; 4]| (0..4).all(|k| (x[k] - y[k]).abs() <= 1e-4);
    for (k, (x, y)) in a.iter().zip(b).enumerate() {
        assert_eq!((x.0, x.2), (y.0, y.2), "{label}: outset area {k} id or place in the hits differs");
        assert!(near(x.1, y.1), "{label}: outset area {k} differs: {:?} vs {:?}", x.1, y.1);
    }
    assert_eq!(copy.hit.hits.len(), fresh.hit.hits.len(), "{label}: hit count differs");
}

fn run(view: fn(&u32, &mut Cx<u32>) -> El, scale: f32, steps: &[(f32, u32)], kept: bool) {
    let mut strict = Runtime::new(0u32, view, (240.0, 260.0), Env::new(true, scale));
    #[cfg(debug_assertions)]
    strict.set_paint_keep_strict(true);
    let mut copy = Runtime::new(0u32, view, (240.0, 260.0), Env::new(true, scale));
    let mut fresh = Runtime::new(0u32, view, (240.0, 260.0), Env::new(true, scale));
    for r in [&mut strict, &mut copy, &mut fresh] {
        r.frame(0.0);
    }
    copy.paint.keep.force_copy = true;
    for (step, &(y, note)) in steps.iter().enumerate() {
        for r in [&mut strict, &mut copy, &mut fresh] {
            r.update(move |s, tx| {
                *s = note;
                tx.scroll_to_instant("scroll", 0.0, y);
                tx.instant();
            });
        }
        strict.frame(1.0 / 60.0);
        copy.frame(1.0 / 60.0);
        fresh.paint.keep.off_once = true;
        fresh.frame(1.0 / 60.0);
        let label = format!("scale={scale} y={y} note={note}");
        assert!(!copy.hit.outset_hits.is_empty(), "{label}: the visible rows have their areas");
        if kept && step > 0 {
            assert!(copy.paint.keep.last_kept > 0, "{label}: the rows are copied");
        }
        assert_eq!(strict.paint_keep_mismatches(), 0, "{label}: a debug check of the copy against a fresh paint");
        same_outsets(&copy, &fresh, &label);
    }
}

#[test]
fn scrolling_rows_that_rebuild_leaves_the_areas_a_fresh_paint_has() {
    for scale in [1.0, 1.25, 2.0] {
        run(plain, scale, &[(0.0, 0), (0.625, 0), (13.375, 0), (40.0, 0), (97.5, 0), (3.0, 0)], false);
    }
}

#[test]
fn memoized_rows_the_paint_copies_and_shifts_have_the_areas_a_fresh_paint_has() {
    for scale in [1.0, 2.0] {
        run(memoed, scale, &[(0.0, 0), (0.0, 1), (0.0, 2), (35.0, 2), (35.0, 3), (80.0, 3)], true);
    }
}
