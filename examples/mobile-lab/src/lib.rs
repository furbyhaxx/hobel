//! A virtual field journal for testing nested scrolling and state retention.
#![forbid(unsafe_code)]

use hobel::{
    AppSpec, Cx, El, GrowthSpec, ScrollSection, ScrollSpec, TextStyle, col, el, oklch, row, text,
};

const SITES: [&str; 6] = [
    "Estuary",
    "Headland",
    "Salt marsh",
    "Lagoon",
    "Dunes",
    "Riverbank",
];
const BIRDS: [&str; 7] = [
    "Grey heron",
    "Little egret",
    "Oystercatcher",
    "Redshank",
    "Dunlin",
    "Curlew",
    "Ringed plover",
];
const RECORDS: usize = 100_000;

#[derive(Default)]
struct Journal {
    site: usize,
    expanded: Option<usize>,
}

fn sites(s: &Journal) -> El {
    let mut strip = row().gap(8.0).px(18.0);
    for (i, name) in SITES.iter().enumerate() {
        let selected = s.site == i;
        let bg = if selected {
            oklch(0.37, 0.075, 174.0)
        } else {
            oklch(0.92, 0.018, 160.0)
        };
        let fg = if selected {
            oklch(1.0, 0.0, 0.0)
        } else {
            oklch(0.3, 0.05, 174.0)
        };
        strip = strip.child(
            row()
                .key(format!("site-{i}"))
                .min_w(108.0)
                .h(44.0)
                .center()
                .radius(22.0)
                .fill(bg)
                .role("radio")
                .label(*name)
                .checked(selected)
                .focusable(true)
                .on_press(move |s: &mut Journal| {
                    if s.site != i {
                        s.site = i;
                        s.expanded = None;
                    }
                })
                .child(text(*name).font(TextStyle::new(14.0, 600.0)).color(fg)),
        );
    }
    col().w_full().h(70.0).child(
        col()
            .key("sites")
            .role("radiogroup")
            .label("Observation site")
            .w_full()
            .h(44.0)
            .scroll_x()
            .child(strip),
    )
}

fn sighting(s: &Journal, i: usize) -> El {
    let open = s.expanded == Some(i);
    let bird = BIRDS[(i + s.site) % BIRDS.len()];
    let count = 1 + (i * 13 + s.site) % 17;
    let ink = oklch(0.28, 0.035, 175.0);
    let muted = oklch(0.46, 0.034, 175.0);
    let details = format!("{}  /  {count} observed", SITES[s.site]);
    let title = row()
        .items_center()
        .gap(12.0)
        .w_full()
        .child(el().size(10.0, 10.0).radius(5.0).fill(oklch(
            0.65,
            0.13,
            [164.0, 50.0, 235.0][i % 3],
        )))
        .child(text(bird).font(TextStyle::new(16.0, 600.0)).color(ink))
        .child(el().grow(1.0))
        .child(
            text(format!("#{:06}", i + 1))
                .font(TextStyle::new(12.0, 500.0))
                .color(muted),
        );
    let mut item = col()
        .w_full()
        .h(if open { 94.0 } else { 64.0 })
        .px(20.0)
        .gap(6.0)
        .justify_center()
        .fill(if open {
            oklch(0.94, 0.035, 168.0)
        } else {
            oklch(0.99, 0.006, 95.0)
        })
        .role("button")
        .label(if open {
            format!("{bird}, {details}")
        } else {
            bird.to_owned()
        })
        .expanded(open)
        .focusable(true)
        .on_press(move |s: &mut Journal| s.expanded = (!open).then_some(i))
        .child(title);
    if open {
        item = item.child(text(details).ml(22.0).color(muted));
    }
    item
}

fn view(_: &Journal, cx: &mut Cx<Journal>) -> El {
    let [top, right, bottom, left] = cx.safe_area();
    let list = col()
        .key("journal")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_sections(
            64.0,
            [
                ScrollSection::block("selector", sites),
                ScrollSection::rows(
                    RECORDS,
                    |_: &Journal, i| format!("entry-{i}").into(),
                    sighting,
                ),
                ScrollSection::block("end", |_: &Journal| {
                    col()
                        .w_full()
                        .h(72.0)
                        .center()
                        .child(text("End of journal").color(oklch(0.46, 0.034, 175.0)))
                }),
            ],
        )
        .virtual_rows_version(RECORDS);
    col()
        .w_full()
        .h_full()
        .pt(top)
        .pr(right)
        .pb(bottom)
        .pl(left)
        .fill(oklch(0.99, 0.006, 95.0))
        .child(
            col()
                .px(20.0)
                .py(18.0)
                .gap(4.0)
                .child(
                    text("FIELD NOTES    /    COAST")
                        .font(TextStyle::new(11.0, 700.0))
                        .color(oklch(0.44, 0.08, 174.0)),
                )
                .child(
                    text("Bird sightings")
                        .font(TextStyle::new(30.0, 700.0))
                        .color(oklch(0.27, 0.045, 174.0)),
                ),
        )
        .child(
            col()
                .key("feed")
                .w_full()
                .grow(1.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(list),
        )
}

/// Run the same fixture on desktop and mobile hosts.
pub fn start() {
    hobel::run(AppSpec::new(
        "Mobile Lab",
        (390.0, 760.0),
        Journal::default,
        view,
    ));
}

hobel::android_main!(start);

#[cfg(test)]
mod tests;
