//! A virtual field journal for testing nested scrolling and state retention.
#![forbid(unsafe_code)]

use hobel::{
    App, AppSpec, Color, Cx, El, GrowthSpec, ScrollSection, ScrollSpec, TextStyle, col, el, oklch,
    row, text,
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
const DAYS: usize = 10_000;
const PER_DAY: usize = 10;
const RECORDS: usize = DAYS * PER_DAY;

#[derive(Default)]
struct Journal {
    site: usize,
    expanded: Option<usize>,
    accent: Option<Color>,
    dev: hobel::DevReload,
}

impl Journal {
    fn birds_seen(&self, record: usize) -> usize {
        1 + (record * 13 + self.site) % 17
    }

    fn accent(&self) -> Color {
        self.accent.unwrap_or_else(|| oklch(0.37, 0.075, 174.0))
    }

    fn apply_reload(&mut self, next: &hobel::DevReload) -> bool {
        self.apply_tokens(next.tokens());
        self.dev = next.clone();
        true
    }

    fn apply_tokens(&mut self, tokens: &std::collections::BTreeMap<String, String>) -> bool {
        let Some(value) = tokens.get("accent") else {
            return false;
        };
        if !value.is_ascii() || value.len() != 7 {
            return false;
        }
        let Some(color) = hobel::color::hex(value) else {
            return false;
        };
        if self.accent == Some(color) {
            return false;
        }
        self.accent = Some(color);
        true
    }
}

fn sites(s: &Journal) -> El {
    let mut strip = row().gap(8.0).px(18.0);
    for (i, name) in SITES.iter().enumerate() {
        let selected = s.site == i;
        let bg = if selected {
            s.accent()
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
    let count = s.birds_seen(i);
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

fn heading(s: &Journal, title: &str, action: &str, destination: &'static str) -> El {
    row()
        .w_full()
        .h(48.0)
        .px(20.0)
        .items_center()
        .justify_between()
        .fill(oklch(0.95, 0.016, 155.0))
        .child(
            text(title.to_owned())
                .font(TextStyle::new(14.0, 600.0))
                .color(oklch(0.3, 0.04, 175.0)),
        )
        .child(
            row()
                .key(format!("jump-{destination}"))
                .role("button")
                .label(action.to_owned())
                .focusable(true)
                .min_w(88.0)
                .h(44.0)
                .center()
                .on_press_tx(move |_: &mut Journal, tx| tx.scroll_key_to(destination, 0.0))
                .child(
                    text(action.to_owned())
                        .font(TextStyle::new(14.0, 600.0))
                        .color(s.accent()),
                ),
        )
}

fn day(s: &Journal, i: usize) -> El {
    let count: usize = (i * PER_DAY..(i + 1) * PER_DAY)
        .map(|record| s.birds_seen(record))
        .sum();
    col()
        .role("listitem")
        .label(format!("Day {}, {count} birds", i + 1))
        .w_full()
        .h_full()
        .padding(4.0)
        .child(
            col()
                .w_full()
                .h_full()
                .center()
                .gap(3.0)
                .radius(8.0)
                .fill(oklch(0.95, 0.016, 155.0))
                .child(text(format!("Day {}", i + 1)).color(oklch(0.4, 0.04, 175.0)))
                .child(
                    text(count.to_string())
                        .font(TextStyle::new(18.0, 600.0))
                        .color(s.accent()),
                ),
        )
}

fn view(s: &Journal, cx: &mut Cx<Journal>) -> El {
    let [top, right, bottom, left] = cx.safe_area();
    let region = s
        .dev
        .asset("region.txt")
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .map(str::trim)
        .filter(|label| !label.is_empty() && label.len() <= 18)
        .unwrap_or("COAST");
    let list = col()
        .key("journal")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_sections(
            64.0,
            [
                ScrollSection::block("selector", sites),
                ScrollSection::sticky_header("records", |s| {
                    heading(s, "Observations", "Daily totals", "days")
                }),
                ScrollSection::rows(
                    RECORDS,
                    |_: &Journal, i| format!("entry-{i}").into(),
                    sighting,
                ),
                ScrollSection::sticky_header("days", |s| {
                    heading(s, "Daily totals", "Back to top", "selector")
                }),
                ScrollSection::grid(
                    "totals",
                    DAYS,
                    3,
                    72.0,
                    |_: &Journal, i| format!("day-{i}").into(),
                    day,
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
        .virtual_rows_version((RECORDS, DAYS));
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
                    text(format!("FIELD NOTES    /    {region}"))
                        .font(TextStyle::new(11.0, 700.0))
                        .color(s.accent()),
                )
                .child(
                    text(hobel::dev_literal!(
                        s.dev,
                        "journal.title",
                        "Bird sightings"
                    ))
                    .font(TextStyle::new(
                        hobel::dev_literal!(s.dev, "journal.size", 30.0f32),
                        700.0,
                    ))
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
        .children(
            s.dev
                .overlay()
                .map(|badge| badge.pin(None, Some(top + 8.0), Some(right + 12.0), None)),
        )
}

/// Run the same fixture on desktop and mobile hosts.
pub fn start() {
    let app = App::new(AppSpec::new(
        "Mobile Lab",
        (390.0, 760.0),
        Journal::default,
        view,
    ));
    let handle = app.handle();
    app.on_ready(move |_| handle.watch_dev_reload(Journal::apply_reload))
        .run();
}

hobel::android_main!(start);

#[cfg(test)]
mod tests;
