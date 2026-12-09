//! Stress scenes for the Lighthouse performance benchmark.
//!
//! Scenes are intentionally written the way a typical developer writes a Rune app out of the box—
//! without hand-tuned `memo(...)` wrappers—so regressions and framework-level wins show up
//! honestly across desktop, web, iOS, and Android.

use rune::{col, el, row, text, Cx, El, GrowthSpec, LiveText, ScrollSpec, TextEdit};
use rune_kit::{
    glyphs, Avatar, Badge, BadgeVariant, Button, ButtonVariant, Chip, ChipVariant, Kit, ListTile,
    NavDestination, NavStack, NavTransition, NavigationBar, NavigationBarStyle, Navigator,
    ProgressButton, Scaffold, TextInput, TopAppBar,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Workload {
    /// Naive dense feed of 400 rounded interactive cards inside a mobile `Scaffold` + floating nav bar.
    #[default]
    DenseFeed,
    /// Virtualized 2,000-row feed via `El::virtual_rows` (shows scroll + paint-shift reuse floor).
    VirtualFeed,
    /// Typing into a search bar beside a 300-card tree (measures full-view commit & relayout cost).
    HeavyCommit,
    /// Rapid route push/pop transitions inside `Navigator` (measures full-screen layers + previous-route cost).
    RouteTransitions,
    /// Layered blur + continuous corners + shadows (measures TBDR pass splits and mobile fragment cost).
    EffectsStress,
}

impl Workload {
    pub const ALL: [Workload; 5] = [
        Workload::DenseFeed,
        Workload::VirtualFeed,
        Workload::HeavyCommit,
        Workload::RouteTransitions,
        Workload::EffectsStress,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::DenseFeed => "dense-feed",
            Self::VirtualFeed => "virtual-feed",
            Self::HeavyCommit => "heavy-commit",
            Self::RouteTransitions => "route-transitions",
            Self::EffectsStress => "effects-stress",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::DenseFeed => "Dense Feed",
            Self::VirtualFeed => "Virtual 2k",
            Self::HeavyCommit => "Heavy Commit",
            Self::RouteTransitions => "Nav Push/Pop",
            Self::EffectsStress => "Blur & Glass",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum DemoRoute {
    Home,
    Detail(u32),
}

pub struct FeedItem {
    pub id: u32,
    pub title: String,
    pub subtitle: String,
    pub tag: &'static str,
    pub liked: bool,
    pub score: u32,
}

pub struct State {
    pub workload: Workload,
    pub auto_drive: bool,
    pub phase_secs: f64,
    pub tick: u64,
    pub scroll_y: f32,
    pub search: TextEdit,
    pub nav: NavStack<DemoRoute>,
    pub nav_depth: u32,
    pub active_tab: String,
    pub docked_nav: bool,
    pub items: Vec<FeedItem>,
    pub hud_line: LiveText,
    pub detail_line: LiveText,
    pub(crate) metrics: crate::metrics::Metrics,
    pub last_hud_tick: u64,
    pub step_seen_encoded: bool,
}

impl State {
    pub(crate) fn new(metrics: crate::metrics::Metrics) -> Self {
        let tags = ["Release", "Android", "Vulkan", "Layout", "Text", "Motion"];
        let items = (0..400u32)
            .map(|i| FeedItem {
                id: i,
                title: format!("Item #{i:03} · Out-of-the-box frame pipeline"),
                subtitle: format!(
                    "Dense card row with avatar, metadata badge, rounded clip and press handler ({} ms target)",
                    if i % 2 == 0 { "8.3" } else { "16.6" }
                ),
                tag: tags[(i as usize) % tags.len()],
                liked: i % 5 == 0,
                score: 10 + (i * 7) % 90,
            })
            .collect();
        let workload = std::env::var("RUNE_LIGHTHOUSE_WORKLOAD")
            .ok()
            .and_then(|v| match v.as_str() {
                "dense-feed" => Some(Workload::DenseFeed),
                "virtual-feed" => Some(Workload::VirtualFeed),
                "heavy-commit" => Some(Workload::HeavyCommit),
                "route-transitions" => Some(Workload::RouteTransitions),
                "effects-stress" => Some(Workload::EffectsStress),
                _ => None,
            })
            .unwrap_or(Workload::DenseFeed);
        Self {
            workload,
            auto_drive: true,
            phase_secs: 0.0,
            tick: 0,
            scroll_y: 0.0,
            search: TextEdit::new(""),
            nav: NavStack::new(DemoRoute::Home),
            nav_depth: 0,
            active_tab: "feed".into(),
            docked_nav: false,
            items,
            hud_line: LiveText::new("warming up…"),
            detail_line: LiveText::new("update p50 -- · encode p50 -- · first --"),
            metrics,
            last_hud_tick: 0,
            step_seen_encoded: false,
        }
    }

    pub fn select_workload(&mut self, workload: Workload) {
        self.workload = workload;
        self.phase_secs = 0.0;
        self.scroll_y = 0.0;
        self.metrics.reset();
        self.hud_line.set("collecting…");
    }

    pub fn refresh_hud(&mut self) {
        let s = self.metrics.summary();
        let first = s
            .first_frame_ms
            .map_or_else(|| "--".into(), |ms| format!("{ms:.0}ms"));
        self.hud_line.set(format!(
            "{:.1} fps · p50 {:.1} / p95 {:.1} / p99 {:.1}ms · jank16 {} (8ms {})",
            s.fps, s.frame_p50_ms, s.frame_p95_ms, s.frame_p99_ms, s.jank_16ms, s.jank_8ms
        ));
        self.detail_line.set(format!(
            "cpu {:.2}/{:.2}ms · enc {:.2}/{:.2}ms · 1st {} · {}f",
            s.update_p50_ms, s.update_p95_ms, s.encode_p50_ms, s.encode_p95_ms, first, s.frames
        ));
    }
}

pub fn render_view(s: &State, cx: &mut Cx<State>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    let body = match s.workload {
        Workload::DenseFeed => dense_feed(s, &k),
        Workload::VirtualFeed => virtual_feed(s, &k),
        Workload::HeavyCommit => heavy_commit(s, &k),
        Workload::RouteTransitions => route_transitions(s, &k, cx),
        Workload::EffectsStress => effects_stress(s, &k),
    };

    let controls = workload_bar(s, &k);
    let hud = hud_strip(s, &k);
    let content = col()
        .key("lighthouse-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(hud)
        .child(controls)
        .child(body);

    let nav_style = if s.docked_nav {
        NavigationBarStyle::Docked
    } else {
        NavigationBarStyle::Floating
    };
    Scaffold::new(content)
        .top_app_bar(
            TopAppBar::new("Rune Lighthouse").trailing(
                Button::new(if s.auto_drive { "Pause" } else { "Run" })
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut State| s.auto_drive = !s.auto_drive)
                    .build(&k),
            ),
        )
        .navigation(
            NavigationBar::new("Benchmark sections", s.active_tab.as_str())
                .style(nav_style)
                .destination(NavDestination::new("feed", "Feed", &glyphs::SEARCH))
                .destination(NavDestination::new("virt", "Virtual", &glyphs::COPY))
                .destination(NavDestination::new("nav", "Nav", &glyphs::CARET_RIGHT))
                .destination(NavDestination::new("fx", "Glass", &glyphs::PLUS))
                .on_select(|s: &mut State, tab| {
                    s.active_tab = tab.to_owned();
                    let next = match tab {
                        "virt" => Workload::VirtualFeed,
                        "nav" => Workload::RouteTransitions,
                        "fx" => Workload::EffectsStress,
                        _ => Workload::DenseFeed,
                    };
                    s.select_workload(next);
                }),
        )
        .build(&k, cx)
}

fn hud_strip(s: &State, k: &Kit) -> El {
    let toggle_label = if s.docked_nav {
        "Nav: Docked"
    } else {
        "Nav: Floating"
    };
    row()
        .key("hud-strip")
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .fill(k.c.layer_01)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text("000.0 fps · p50 00.0ms · p95 00.0ms · jank16 000")
                        .key("hud-primary")
                        .font(k.ty.small_medium)
                        .color(k.c.text_base)
                        .truncate()
                        .live_text(&s.hud_line),
                )
                .child(
                    text("cpu p50 0.00ms (p95 0.00ms) · enc 0.00ms · 1st 000ms · 0000f")
                        .key("hud-detail")
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .truncate()
                        .live_text(&s.detail_line),
                ),
        )
        .child(
            Button::new(toggle_label)
                .variant(ButtonVariant::Outline)
                .on_press(|s: &mut State| {
                    s.docked_nav = !s.docked_nav;
                    s.metrics.reset();
                })
                .build(k),
        )
        .child(
            Button::new("Reset")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut State| s.metrics.reset())
                .build(k),
        )
}

fn workload_bar(s: &State, k: &Kit) -> El {
    let mut chips = row().key("workload-chips").gap(6.0).px(12.0).py(8.0);
    for w in Workload::ALL {
        chips = chips.child(
            Chip::new(w.label())
                .variant(ChipVariant::Filter)
                .selected(s.workload == w)
                .on_press(move |s: &mut State| s.select_workload(w))
                .build(k),
        );
    }
    col().key("workload-strip").w_full().scroll_x().child(chips)
}

fn feed_card(item: &FeedItem, k: &Kit) -> El {
    let id = item.id;
    row()
        .key(format!("card-{id}"))
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .radius(14.0)
        .clip_rounded(14.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_muted)
        .child(Avatar::new(&item.title).squircle().build(k))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(item.title.clone())
                                .font(k.ty.body_medium)
                                .color(k.c.text_base)
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(Badge::new(item.tag).variant(BadgeVariant::Neutral).build(k)),
                )
                .child(
                    text(item.subtitle.clone())
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .max_lines(2)
                        .w_full(),
                ),
        )
        .child(
            Button::new(if item.liked {
                format!("★ {}", item.score)
            } else {
                format!("☆ {}", item.score)
            })
            .variant(if item.liked {
                ButtonVariant::Submit
            } else {
                ButtonVariant::Neutral
            })
            .on_press(move |s: &mut State| {
                if let Some(it) = s.items.get_mut(id as usize) {
                    it.liked = !it.liked;
                    it.score = if it.liked {
                        it.score + 1
                    } else {
                        it.score.saturating_sub(1)
                    };
                }
            })
            .build(k),
        )
}

fn dense_feed(s: &State, k: &Kit) -> El {
    let mut list = col().key("dense-list").w_full().px(12.0).py(8.0).gap(8.0);
    for item in &s.items {
        list = list.child(feed_card(item, k));
    }
    col()
        .key("bench-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(list)
}

fn virtual_feed(_s: &State, k: &Kit) -> El {
    let k_owned = k.clone();
    let list = col()
        .key("virtual-list")
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .growth(GrowthSpec::default())
        .virtual_rows(
            2_000,
            92.0,
            |_: &State, i| format!("vrow-{i}").into(),
            move |s: &State, i| {
                let item = &s.items[i % s.items.len()];
                row()
                    .w_full()
                    .h(84.0)
                    .padding(12.0)
                    .gap(10.0)
                    .radius(14.0)
                    .clip_rounded(14.0)
                    .fill(k_owned.c.layer_01)
                    .border(1.0, k_owned.c.border_muted)
                    .center_y()
                    .child(Avatar::new(&item.title).squircle().build(&k_owned))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(3.0)
                            .child(
                                text(format!("Row #{i:04} · {}", item.title))
                                    .font(k_owned.ty.body_medium)
                                    .color(k_owned.c.text_base)
                                    .truncate(),
                            )
                            .child(
                                text(item.subtitle.clone())
                                    .font(k_owned.ty.small)
                                    .color(k_owned.c.text_muted)
                                    .truncate(),
                            ),
                    )
                    .child(
                        Badge::new(item.tag)
                            .variant(BadgeVariant::Neutral)
                            .build(&k_owned),
                    )
            },
        );
    col()
        .key("bench-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(list)
}

fn heavy_commit(s: &State, k: &Kit) -> El {
    let query = s.search.text.to_ascii_lowercase();
    let search = TextInput::new(&s.search)
        .label("Filter 300 cards")
        .placeholder("Type to trigger live commits…")
        .on_edit(|s: &mut State| &mut s.search)
        .build(k)
        .w_full();
    let mut list = col().key("commit-list").w_full().gap(8.0).py(8.0);
    let mut matched = 0usize;
    for item in s.items.iter().take(300) {
        if !query.is_empty() && !item.title.to_ascii_lowercase().contains(&query) {
            continue;
        }
        matched += 1;
        list = list.child(feed_card(item, k));
    }
    col()
        .key("heavy-commit-wrap")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(12.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(search.grow(1.0))
                .child(
                    Badge::new(format!("{matched} rows · tick {}", s.tick))
                        .variant(BadgeVariant::Neutral)
                        .build(k),
                ),
        )
        .child(
            col()
                .key("bench-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
        )
}

fn route_transitions(s: &State, k: &Kit, cx: &mut Cx<State>) -> El {
    let items_preview = &s.items;
    let nav_view = Navigator::new("bench-nav", &s.nav, |route, _cx| match route {
        DemoRoute::Home => {
            let mut list = col().w_full().gap(8.0).padding(12.0);
            for item in items_preview.iter().take(40) {
                let id = item.id;
                list = list.child(
                    ListTile::new(&item.title)
                        .subtitle(&item.subtitle)
                        .leading(Avatar::new(&item.title).squircle().build(k))
                        .divider(true)
                        .on_press(move |s: &mut State| {
                            s.nav_depth += 1;
                            s.nav.push(DemoRoute::Detail(id));
                        })
                        .build(k),
                );
            }
            col()
                .w_full()
                .h_full()
                .fill(k.c.bg_base)
                .scroll(ScrollSpec::default())
                .child(list)
        }
        DemoRoute::Detail(id) => {
            let item = &items_preview[(*id as usize) % items_preview.len()];
            col()
                .w_full()
                .h_full()
                .fill(k.c.bg_base)
                .padding(16.0)
                .gap(12.0)
                .child(
                    text(format!("Detail route #{id}"))
                        .font(k.ty.body_medium)
                        .color(k.c.text_base),
                )
                .child(
                    text(item.subtitle.clone())
                        .font(k.ty.body)
                        .color(k.c.text_muted)
                        .wrap(),
                )
                .child(
                    row()
                        .gap(8.0)
                        .child(
                            Button::new("Push deeper")
                                .variant(ButtonVariant::Submit)
                                .on_press(|s: &mut State| {
                                    s.nav_depth += 1;
                                    s.nav.push(DemoRoute::Detail(s.nav_depth));
                                })
                                .build(k),
                        )
                        .child(
                            Button::new("Pop")
                                .variant(ButtonVariant::Neutral)
                                .on_press(|s: &mut State| {
                                    let _ = s.nav.pop();
                                })
                                .build(k),
                        ),
                )
        }
    })
    .transition(NavTransition::Slide)
    .on_pop(|s: &mut State| {
        let _ = s.nav.pop();
    })
    .build(cx);

    col().w_full().grow(1.0).min_h(0.0).child(nav_view)
}

fn effects_stress(s: &State, k: &Kit) -> El {
    let mut bg = col().key("fx-bg").w_full().px(12.0).py(8.0).gap(8.0);
    for item in s.items.iter().take(60) {
        bg = bg.child(feed_card(item, k));
    }
    let progress = 0.42_f32;
    let floating_card = k.elevate(
        col()
            .key("fx-glass-card")
            .w(280.0)
            .padding(14.0)
            .gap(8.0)
            .radius(20.0)
            .continuous_corners()
            .clip_rounded(20.0)
            .fill(k.c.layer_01.alpha(0.78))
            .border(0.5, k.c.border_muted)
            .backdrop_blur(18.0)
            .child(
                text("Live Glass Panel")
                    .font(k.ty.body_medium)
                    .color(k.c.text_base),
            )
            .child(
                ProgressButton::new("Backdrop Blur + Squircle + Shadow")
                    .icon(&glyphs::CARET_RIGHT)
                    .progress(progress)
                    .on_press(|s: &mut State| s.auto_drive = !s.auto_drive)
                    .build(k),
            ),
        &k.elevation.floating,
    );
    el().key("fx-stage")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            col()
                .key("bench-scroll")
                .w_full()
                .h_full()
                .scroll(ScrollSpec::default())
                .child(bg),
        )
        .child(floating_card.absolute(20.0, 24.0))
}
