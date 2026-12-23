//! Compare a hand-indexed homogeneous list with the same feed expressed as
//! mixed sections. Run with --profile perf. Times include wheel dispatch and
//! headless frame work, excluding setup, GPU upload and window presentation.
use hobel::{Cx, El, Env, GrowthSpec, Runtime, ScrollSection, ScrollSpec, col, el};

const ITEMS: usize = 100_000;
const CELLS: usize = 10_000;
const COLUMNS: usize = 3;
const GRID: usize = CELLS.div_ceil(COLUMNS);
const FRAMES: usize = 240;
const STEP: f64 = 1.0 / 120.0;

fn item(_: &bool, i: usize) -> El {
    el().w_full()
        .h(if i.is_multiple_of(2) { 32.0 } else { 48.0 })
        .role("listitem")
}

fn tile(_: &bool, _: usize) -> El {
    el().w_full().h(40.0).role("listitem")
}

fn view(mixed: &bool, _: &mut Cx<bool>) -> El {
    let stack = col()
        .key("rows")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows_version(1);
    let header = |_: &bool| el().w_full().h(40.0);
    let stack = if *mixed {
        stack.virtual_sections(
            40.0,
            [
                ScrollSection::sticky_header("title", header),
                ScrollSection::rows(ITEMS, |_: &bool, i| format!("item-{i}").into(), item),
                ScrollSection::grid(
                    "grid",
                    CELLS,
                    COLUMNS,
                    40.0,
                    |_: &bool, i| format!("tile-{i}").into(),
                    tile,
                ),
                ScrollSection::block("end", header),
            ],
        )
    } else {
        stack
            .virtual_rows(
                ITEMS + GRID + 2,
                40.0,
                |_: &bool, i| match i {
                    0 => "title".into(),
                    1..=ITEMS => format!("item-{}", i - 1).into(),
                    n if n == ITEMS + GRID + 1 => "end".into(),
                    _ => format!("grid:row:{}", i - ITEMS - 1).into(),
                },
                move |s: &bool, i| match i {
                    0 => header(s),
                    1..=ITEMS => item(s, i - 1),
                    n if n == ITEMS + GRID + 1 => header(s),
                    _ => {
                        let start = (i - ITEMS - 1) * COLUMNS;
                        col()
                            .role("group")
                            .w_full()
                            .h(40.0)
                            .equal_columns(COLUMNS)
                            .children((start..(start + COLUMNS).min(CELLS)).map(|j| {
                                tile(s, j)
                                    .key(format!("tile-{j}"))
                                    .position_in_set(j + 1, CELLS)
                            }))
                    }
                },
            )
            .virtual_sticky_headers([0])
    };
    col()
        .key("feed")
        .w_full()
        .h_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(stack)
}

fn sample(mixed: bool, grid: bool) -> [f64; 6] {
    let mut rt = Runtime::new(mixed, view, (360.0, 320.0), Env::new(true, 1.0));
    rt.frame(0.0);
    if grid {
        rt.update(|_, tx| tx.scroll_to_instant("feed", 0.0, 4_010_000.0));
    }
    for _ in 0..30 {
        if !rt.frame(STEP) {
            break;
        }
    }
    let before = rt.stats;
    let mut elapsed = Vec::with_capacity(FRAMES);
    let mut peak = 0usize;
    let mut layouts = 0usize;
    for _ in 0..FRAMES {
        let commits = rt.stats.commits;
        let start = hobel::time::now();
        rt.wheel(120.0, 180.0, -24.0);
        rt.frame(STEP);
        elapsed.push(start.elapsed().as_secs_f64() * 1000.0);
        if commits != rt.stats.commits || peak == 0 {
            let mounted = rt.elements();
            if peak == 0 {
                let prefix = if grid { "tile-" } else { "item-" };
                assert!(mounted.iter().any(|e| e.visible[3] > 0.0
                    && e.key.as_deref().is_some_and(|k| k.starts_with(prefix))));
            }
            peak = peak.max(mounted.len());
            layouts = layouts.max(rt.stats.layout_nodes);
        }
    }
    elapsed.sort_by(f64::total_cmp);
    [
        elapsed[FRAMES / 2],
        elapsed[FRAMES * 95 / 100],
        elapsed[FRAMES - 1],
        peak as f64,
        (rt.stats.commits - before.commits) as f64,
        layouts as f64,
    ]
}

#[allow(clippy::assertions_on_constants, reason = "a const assertion would break debug checks of this example")]
fn main() {
    assert!(!cfg!(debug_assertions), "run with --profile perf");
    for grid in [false, true] {
        let mut runs = [Vec::new(), Vec::new()];
        for i in 0..=7 {
            for mixed in [i % 2 == 0, i % 2 != 0] {
                let values = sample(mixed, grid);
                if i > 0 {
                    runs[usize::from(mixed)].push(values);
                }
            }
        }
        for (mixed, samples) in runs.iter().enumerate() {
            for (j, metric) in [
                "p50_ms",
                "p95_ms",
                "max_ms",
                "peak_nodes",
                "commits",
                "peak_layout_nodes",
            ]
            .iter()
            .enumerate()
            {
                let mut values = samples.iter().map(|s| s[j]).collect::<Vec<_>>();
                values.sort_by(f64::total_cmp);
                println!(
                    "grid={grid} mixed={mixed} metric={metric} median={:.4} samples={values:?}",
                    values[values.len() / 2]
                );
            }
        }
    }
}
