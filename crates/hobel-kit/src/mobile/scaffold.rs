use std::rc::Rc;

use hobel::{
    col, icon, row, text, Align, Cursor, Cx, El, GridTrack, Icon, Orientation, ScrollSpec, TextStyle, Transition, Tx,
};

use super::widgets::FloatingActionButton;
use crate::{Acts, Button, ControlSize, Kit};

/// Visual presentation of a [`TopAppBar`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TopAppBarStyle {
    /// Translucent frosted bar with a subtle bottom hairline and a semibold title.
    #[default]
    Standard,
    /// Transparent bar that floats over full-bleed hero artwork with frosted circular button pills.
    Overlay,
    /// Editorial large-title header with trailing circular action buttons on a single row.
    Large,
}

/// Visual presentation of a compact [`NavigationBar`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavigationBarStyle {
    /// Floating frosted-glass capsule hovering over the bottom of the body.
    #[default]
    Floating,
    /// Full-width frosted edge-to-edge bar with a subtle top hairline.
    Docked,
}

/// A title bar with a back button and optional actions on either side.
pub struct TopAppBar {
    title: String,
    style: TopAppBarStyle,
    frosted: bool,
    back: Option<(String, Acts)>,
    leading: Vec<El>,
    trailing: Vec<El>,
}

impl TopAppBar {
    /// Creates a bar with a title. Supply translated titles and action labels from the app.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            style: TopAppBarStyle::Standard,
            frosted: false,
            back: None,
            leading: Vec::new(),
            trailing: Vec::new(),
        }
    }

    /// Enables live backdrop blur (`El::backdrop_blur`) behind [`TopAppBarStyle::Overlay`] pills.
    /// Off by default so mobile tile GPUs avoid mid-frame render-pass splits.
    pub fn frosted(mut self, enabled: bool) -> Self {
        self.frosted = enabled;
        self
    }

    /// Sets the bar's visual style.
    pub fn style(mut self, style: TopAppBarStyle) -> Self {
        self.style = style;
        self
    }

    /// Floats transparently over hero artwork with frosted circular pills behind buttons.
    pub fn overlay(mut self) -> Self {
        self.style = TopAppBarStyle::Overlay;
        self
    }

    /// Renders an editorial large title alongside trailing action buttons in one row.
    pub fn large(mut self) -> Self {
        self.style = TopAppBarStyle::Large;
        self
    }

    /// Adds a labelled back button. Its chevron follows layout direction.
    pub fn on_back<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S) + 'static) -> Self {
        let mut act = Acts::new();
        act.press(f);
        self.back = Some((label.into(), act));
        self
    }

    /// Adds an action before the title. Build custom controls with touch metrics on touch screens.
    pub fn leading(mut self, action: El) -> Self {
        self.leading.push(action);
        self
    }

    /// Adds an action after the title.
    pub fn trailing(mut self, action: El) -> Self {
        self.trailing.push(action);
        self
    }

    /// Builds a standalone bar. [`Scaffold`] additionally keeps it clear of the top safe area.
    pub fn build(self, k: &Kit) -> El {
        self.render(k, false)
    }

    fn render(self, k: &Kit, reduced_transparency: bool) -> El {
        let touch = super::touch_metrics(k);
        let style = self.style;
        let overlay = style == TopAppBarStyle::Overlay;
        let large = style == TopAppBarStyle::Large;
        let pill_fill = if k.c.layer_02.a > 0.9 {
            super::scale_alpha(k.c.layer_02, if k.dark { 0.72 } else { 0.82 })
        } else {
            k.c.layer_02
        };
        let frosted = self.frosted && !reduced_transparency;
        let glass_fill = super::scale_alpha(
            k.c.layer_01,
            if reduced_transparency {
                1.0
            } else if frosted {
                if k.dark {
                    0.74
                } else {
                    0.86
                }
            } else if k.dark {
                0.90
            } else {
                0.94
            },
        );
        let rim = super::glass_rim(k);
        let overlay_pill = |child: El| {
            let mut pill = row()
                .min_w(if touch { 44.0 } else { 40.0 })
                .min_h(if touch { 44.0 } else { 40.0 })
                .center()
                .radius(999.0)
                .fill(glass_fill)
                .border(0.5, rim)
                .child(child);
            if frosted {
                pill = pill.backdrop_blur(14.0);
            }
            k.elevate(pill, &k.elevation.raised)
        };
        let back = self.back.map(|(label, act)| {
            let m = k.icon_button_metrics(ControlSize::Regular);
            let size = if touch { m.size.max(44.0) } else { m.size.max(36.0) };
            let mut button = row()
                .key("app-bar-back")
                .size(size, size)
                .center()
                .radius(999.0)
                .fill(if overlay { glass_fill } else { pill_fill })
                .role("button")
                .label(label)
                .cursor(Cursor::Pointer)
                .child(icon(&crate::glyphs::CHEVRON_LEFT, m.icon).mirror_in_rtl().color(k.c.icon_base).a11y_hidden());
            if overlay {
                button = button.border(0.5, rim);
                if frosted {
                    button = button.backdrop_blur(14.0);
                }
                button = k.elevate(button, &k.elevation.raised);
            }
            act.apply(k.focus_ring(k.interactive(button), 2.0, -2.0), true)
        });
        let wrap_actions = |items: Vec<El>| -> Vec<El> {
            if overlay {
                items.into_iter().map(overlay_pill).collect()
            } else {
                items
            }
        };
        let leading = wrap_actions(self.leading);
        let trailing = wrap_actions(self.trailing);
        let title_font = if large {
            TextStyle { size: 28.0, weight: 700.0, line_height: 34.0, tracking: -0.4, ..k.ty.body_medium }
        } else {
            TextStyle { size: 17.0, weight: 600.0, line_height: 22.0, ..k.ty.body_medium }
        };
        let title_el = if overlay && self.title.trim().is_empty() {
            row().grow(1.0)
        } else {
            text(self.title)
                .key("app-bar-title")
                .role("heading")
                .font(title_font)
                .color(k.c.text_base)
                .truncate()
                .grow(1.0)
        };
        let line_h = match style {
            TopAppBarStyle::Large => {
                if touch {
                    60.0
                } else {
                    56.0
                }
            }
            TopAppBarStyle::Standard | TopAppBarStyle::Overlay => {
                if touch {
                    56.0
                } else {
                    48.0
                }
            }
        };
        let line = row()
            .w_full()
            .min_h(line_h)
            .px(16.0)
            .gap(10.0)
            .items_center()
            .children(back)
            .children(leading)
            .child(title_el)
            .children(trailing);
        let bar = col().key("top-app-bar").role("banner").w_full().child(line);
        match style {
            TopAppBarStyle::Overlay => bar,
            TopAppBarStyle::Large => bar.fill(k.c.bg_base),
            TopAppBarStyle::Standard => bar.fill(k.c.bg_base).border_sides([0.0, 0.0, 0.5, 0.0], k.c.border_muted),
        }
    }
}

/// A destination shared by the compact bar and the expanded sidebar.
pub struct NavDestination {
    /// Stable ID used for selection and activation.
    pub id: String,
    /// Visible and accessible name.
    pub label: String,
    /// Destination glyph.
    pub icon: &'static Icon,
    /// Optional short badge, such as an unread count.
    pub badge: Option<String>,
}

impl NavDestination {
    /// Creates a destination without a badge.
    pub fn new(id: impl Into<String>, label: impl Into<String>, icon: &'static Icon) -> Self {
        Self { id: id.into(), label: label.into(), icon, badge: None }
    }

    /// Adds a short badge, also reported as an accessible description.
    pub fn badge(mut self, badge: impl Into<String>) -> Self {
        self.badge = Some(badge.into());
        self
    }
}

type Select<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;

/// Tab destinations shown in a bottom bar or, in an expanded [`Scaffold`], a sidebar.
pub struct NavigationBar<S> {
    label: String,
    selected: String,
    style: NavigationBarStyle,
    frosted: bool,
    brand: Option<(String, &'static Icon)>,
    header: Option<El>,
    footer: Option<El>,
    destinations: Vec<NavDestination>,
    select: Option<Select<S>>,
}

impl<S: 'static> NavigationBar<S> {
    /// Creates a navigation landmark with an accessible `label` and the selected destination ID.
    pub fn new(label: impl Into<String>, selected: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            selected: selected.into(),
            style: NavigationBarStyle::Floating,
            frosted: false,
            brand: None,
            header: None,
            footer: None,
            destinations: Vec::new(),
            select: None,
        }
    }

    /// Sets the compact bar's visual style ([`NavigationBarStyle::Floating`] by default).
    pub fn style(mut self, style: NavigationBarStyle) -> Self {
        self.style = style;
        self
    }

    /// Enables live backdrop blur (`El::backdrop_blur`) behind the floating navigation capsule.
    /// Off by default so mobile tile GPUs render the screen in a single render pass without
    /// mid-frame framebuffer copies.
    pub fn frosted(mut self, enabled: bool) -> Self {
        self.frosted = enabled;
        self
    }

    /// Uses a full-width frosted docked bottom bar on compact screens instead of a floating capsule.
    pub fn docked(mut self) -> Self {
        self.style = NavigationBarStyle::Docked;
        self
    }

    /// Adds an optional header above the destination list when rendered as an expanded sidebar.
    pub fn header(mut self, header: El) -> Self {
        self.header = Some(header);
        self
    }

    /// Shows the app's name and mark at the top of the expanded sidebar.
    pub fn brand(mut self, name: impl Into<String>, mark: &'static Icon) -> Self {
        self.brand = Some((name.into(), mark));
        self
    }

    /// Adds content at the bottom of the expanded sidebar: an account, a sync status.
    pub fn footer(mut self, footer: El) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Appends a destination. IDs must be unique within the bar.
    pub fn destination(mut self, item: NavDestination) -> Self {
        self.destinations.push(item);
        self
    }

    /// Activates a destination by ID, for example by calling [`crate::TabNav::select`].
    pub fn on_select(self, f: impl Fn(&mut S, &str) + 'static) -> Self {
        self.on_select_tx(move |s, id, _| f(s, id))
    }

    /// Like [`Self::on_select`], with access to the transaction.
    pub fn on_select_tx(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.select = Some(Rc::new(f));
        self
    }

    /// Builds a standalone horizontal navigation bar without safe-area padding.
    pub fn build(self, k: &Kit) -> El {
        self.render(k, false, None, false, false)
    }

    fn render(self, k: &Kit, sidebar: bool, width: Option<f32>, reduced_transparency: bool, touch: bool) -> El {
        let orientation = if sidebar { Orientation::Vertical } else { Orientation::Horizontal };
        let floating = !sidebar && self.style == NavigationBarStyle::Floating;
        let compact_min = 48.0 * self.destinations.len() as f32;
        let tabs = if sidebar {
            col().gap(4.0).padding(10.0)
        } else {
            let tracks = vec![GridTrack::new(48.0, 1.0); self.destinations.len()];
            let row_el = match width {
                Some(w) => row().w(w.max(compact_min)).grid_columns(&tracks),
                None => row().w_full().grid_columns(&tracks),
            };
            if floating {
                row_el.padding(4.0).gap(4.0)
            } else {
                row_el.px(8.0).py(4.0).gap(4.0)
            }
        };
        let mut tabs = tabs.key("destination-tabs").role("tablist").label(self.label.clone()).orientation(orientation);
        if self.select.is_some() && self.destinations.iter().any(|item| item.id == self.selected) {
            tabs = tabs.focus_group();
        }
        let sidebar_row_h = if touch { 44.0 } else { 38.0 };
        for item in self.destinations {
            let active = item.id == self.selected;
            let active_pill = if sidebar {
                k.c.layer_03
            } else if k.c.layer_03.a > 0.9 {
                k.c.layer_03.alpha(0.85)
            } else if k.dark {
                k.c.layer_03
            } else {
                k.c.layer_03.alpha(k.c.layer_03.a.min(0.14))
            };
            let color = if active { super::accent_text(k, active_pill, k.c.layer_01) } else { k.c.text_muted };
            let ink = if active { k.c.icon_accent } else { k.c.icon_muted };
            let badge_fill = k.alpha(k.c.bg_accent, 0.16);
            let badge = item.badge.as_ref().map(|value| {
                text(value.clone())
                    .font(k.ty.small_medium)
                    .color(super::accent_text(k, badge_fill, if active { crate::over(active_pill, k.c.layer_01) } else { k.c.layer_01 }))
                    .fill(badge_fill)
                    .px(5.0)
                    .radius(999.0)
                    .a11y_hidden()
            });
            let glyph = icon(item.icon, 20.0).color(ink).a11y_hidden();
            // Tabs share the phone's width, so their labels stop growing with the text size early, as the systems' do.
            let tab_size = k.ty.small_medium.size.min(15.0);
            let tab_font = TextStyle { size: tab_size, line_height: (tab_size * 1.34).round(), ..k.ty.small_medium };
            let label = text(item.label.clone())
                .font(if sidebar { k.ty.ui_medium } else { tab_font })
                .color(color)
                .truncate()
                .a11y_hidden();
            let tile = if sidebar {
                row()
                    .w_full()
                    .min_h(sidebar_row_h)
                    .center_y()
                    .gap(10.0)
                    .px(12.0)
                    .child(glyph)
                    .child(label.grow(1.0))
                    .children(badge)
            } else {
                let symbol = row().center().gap(4.0).child(glyph).children(badge);
                col()
                    .min_w(48.0)
                    .min_h(if floating { 52.0 } else { 56.0 })
                    .center()
                    .gap(3.0)
                    .px(6.0)
                    .child(symbol)
                    .child(label.w_full().align(Align::Center))
            };
            let tile_radius = if sidebar { 10.0 } else { 999.0 };
            let tile = tile
                .key(item.id.clone())
                .role("tab")
                .label(item.label)
                .description(item.badge.unwrap_or_default())
                .checked(active)
                .focus_selected(active)
                .radius(tile_radius);
            let tile = if active { tile.fill(active_pill) } else { tile };
            let tile = match &self.select {
                Some(select) => {
                    let select = select.clone();
                    k.focus_ring(k.interactive(tile), 2.0, -2.0).on_press_tx(move |s, tx| select(s, &item.id, tx))
                }
                None => tile.disabled(true),
            };
            tabs = tabs.child(tile);
        }
        let bar = col().role("navigation").label(self.label);
        if sidebar {
            let brand = self.brand.map(|(name, mark)| {
                row()
                    .w_full()
                    .gap(10.0)
                    .center_y()
                    .px(16.0)
                    .pt(16.0)
                    .pb(8.0)
                    .child(
                        row()
                            .size(32.0, 32.0)
                            .center()
                            .radius(k.radius.md)
                            .fill(k.c.bg_accent)
                            .child(icon(mark, 18.0).color(super::ink_on_accent(k, k.c.bg_accent)))
                            .a11y_hidden(),
                    )
                    .child(text(name).font(k.ty.body_medium).color(k.c.text_base).truncate().grow(1.0))
            });
            bar.key("navigation-sidebar")
                .w(crate::SIDEBAR_WIDTH)
                .h_full()
                .min_h(0.0)
                .fill(k.c.layer_01)
                .border_sides([0.0, 1.0, 0.0, 0.0], k.c.border_muted)
                .children(brand)
                .children(self.header)
                .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(tabs))
                .children(self.footer.map(|footer| col().w_full().padding(12.0).child(footer)))
        } else if floating {
            let frosted = self.frosted && !reduced_transparency;
            let fill_alpha = if reduced_transparency {
                1.0
            } else if frosted {
                if k.dark {
                    0.84
                } else {
                    0.88
                }
            } else if k.dark {
                0.94
            } else {
                0.96
            };
            let mut bar = bar
                .key("navigation-bar")
                .w_full()
                .radius(999.0)
                .clip_rounded(999.0)
                .fill(super::scale_alpha(k.c.layer_01, fill_alpha))
                .border(0.5, super::glass_rim(k))
                .transition(Transition::none());
            if frosted {
                bar = bar.continuous_corners().backdrop_blur(20.0);
            }
            let bar = k.elevate(bar, &k.elevation.floating);
            if width.is_some_and(|w| w < compact_min) {
                bar.child(col().w_full().scroll_x().child(tabs))
            } else {
                bar.child(tabs)
            }
        } else {
            // Docked bottom bars sit below the body rather than floating over scrolling content,
            // so keep them opaque and avoid a per-frame full-width backdrop blur pass on mobile GPUs.
            let bar = bar
                .key("navigation-bar")
                .w_full()
                .fill(k.c.layer_01)
                .border_sides([0.5, 0.0, 0.0, 0.0], k.c.border_muted)
                .transition(Transition::none());
            if width.is_some_and(|w| w < compact_min) {
                bar.child(col().w_full().scroll_x().child(tabs))
            } else {
                bar.child(tabs)
            }
        }
    }
}

/// Places app chrome around a body. At 720 pt the bottom tabs become a sidebar.
///
/// Pass an ordinary body or a rendered [`crate::Navigator`]. Selection stays in app state,
/// so changing width does not change routes.
pub struct Scaffold<S> {
    body: El,
    top: Option<TopAppBar>,
    navigation: Option<NavigationBar<S>>,
    bottom: Option<El>,
    floating: Option<FloatingActionButton>,
    primary: Option<(String, &'static Icon, Acts)>,
    toasts: Option<El>,
    breakpoint: f32,
}

impl<S: 'static> Scaffold<S> {
    /// Creates a shell for `body` with no bars.
    pub fn new(body: El) -> Self {
        Self {
            body,
            top: None,
            navigation: None,
            bottom: None,
            floating: None,
            primary: None,
            toasts: None,
            breakpoint: crate::SIDEBAR_BREAKPOINT,
        }
    }

    /// Sets the width in logical points at which the navigation moves to the sidebar.
    pub fn breakpoint(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.breakpoint = width;
        }
        self
    }

    /// Places a bar above the body.
    pub fn top_app_bar(mut self, bar: TopAppBar) -> Self {
        self.top = Some(bar);
        self
    }

    /// Adds the same destinations to the compact bar and expanded sidebar.
    pub fn navigation(mut self, bar: NavigationBar<S>) -> Self {
        self.navigation = Some(bar);
        self
    }

    /// Places persistent content below the body and above the tab bar or software keyboard.
    pub fn bottom_bar(mut self, bar: El) -> Self {
        self.bottom = Some(bar);
        self
    }

    /// Floats an action over the end of the body, above the bottom bars.
    pub fn floating_action(mut self, action: FloatingActionButton) -> Self {
        self.floating = Some(action);
        self
    }

    /// The app's one main action, such as "New note": a floating button above the bottom bar, or an
    /// accent button at the top of the expanded sidebar.
    pub fn primary_action(
        mut self,
        label: impl Into<String>,
        icon: &'static Icon,
        f: impl Fn(&mut S) + 'static,
    ) -> Self {
        let mut acts = Acts::new();
        acts.press(f);
        self.primary = Some((label.into(), icon, acts));
        self
    }

    /// Places a [`ToastQueue`](crate::ToastQueue)'s cards over the bottom of the body: across it
    /// and above the floating button on phones, in the corner of a wide window.
    pub fn toasts(mut self, cards: El) -> Self {
        self.toasts = Some(cards);
        self
    }

    /// Reads the window size, safe area, keyboard inset and pointer density from `cx`.
    pub fn build(mut self, k: &Kit, cx: &Cx<S>) -> El {
        let width = cx.window_size().0;
        let compact = width < self.breakpoint;
        let round = cx.is_round_screen();
        let [top, right, bottom, left] = super::wear::round_screen_insets(cx.window_size(), cx.safe_area(), round);
        let keyboard = cx.keyboard_inset();
        let touch = cx.touch_controls();
        let reduced_transparency = cx.system_reduced_transparency();
        let adapted = ((compact || touch) && !super::touch_metrics(k)).then(|| k.clone().with_touch_metrics());
        let k = adapted.as_ref().unwrap_or(k);
        let overlay_top = self.top.as_ref().is_some_and(|bar| bar.style == TopAppBarStyle::Overlay);
        let has_header = self.top.is_some();
        let mut navigation = self.navigation.filter(|bar| !bar.destinations.is_empty());
        let has_sidebar = !compact && navigation.is_some();
        if let Some((label, glyph, acts)) = self.primary {
            match navigation.as_mut().filter(|_| has_sidebar) {
                Some(bar) => {
                    let button = Button::new(label).primary().icon(glyph).control_size(ControlSize::Large).build(k);
                    let button = acts.apply(button.key("scaffold-primary-action").w_full(), true);
                    let slot = col().w_full().px(12.0).pt(12.0).pb(4.0).child(button);
                    bar.header = Some(match bar.header.take() {
                        Some(header) => col().w_full().child(header).child(slot),
                        None => slot,
                    });
                }
                None => self.floating = Some(FloatingActionButton::with_acts(glyph, label, acts)),
            }
        }
        let floating_nav = compact
            && keyboard == 0.0
            && navigation.as_ref().is_some_and(|bar| bar.style == NavigationBarStyle::Floating);

        if floating_nav {
            let nav_bar = navigation.take().map(|bar| {
                let avail = (width - left - right - 32.0).max(0.0);
                bar.render(k, false, Some(avail), reduced_transparency, touch)
            });
            let nav_margin_bottom = bottom.max(12.0);
            let mut chrome =
                col().key("scaffold-bottom-chrome").pin(Some(0.0), None, Some(0.0), Some(nav_margin_bottom)).gap(8.0);
            chrome = chrome.children(self.toasts.map(|cards| col().w_full().px(16.0).child(cards.w_full())));
            if let Some(fab) = self.floating {
                chrome =
                    chrome.child(row().w_full().justify_end().px(16.0).mb(4.0).child(fab.build(k).key("scaffold-fab")));
            }
            if let Some(bar) = self.bottom {
                chrome = chrome.child(col().w_full().px(12.0).child(bar.w_full()));
            }
            if let Some(tabs) = nav_bar {
                chrome = chrome.child(col().w_full().px(16.0).child(tabs));
            }
            let body = col()
                .key("scaffold-body")
                .role("main")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(self.body.w_full().grow(1.0).min_h(0.0));
            let mut main = col().key("scaffold-main").h_full().grow(1.0).min_w(0.0).pt(if has_header || overlay_top {
                0.0
            } else {
                top
            });
            if overlay_top {
                main = main
                    .child(body)
                    .children(self.top.map(|bar| {
                        bar.render(k, reduced_transparency).pt(top).pin(Some(0.0), Some(0.0), Some(0.0), None)
                    }))
                    .child(chrome);
            } else {
                main = main
                    .children(self.top.map(|bar| bar.render(k, reduced_transparency).pt(top)))
                    .child(body)
                    .child(chrome);
            }
            return row().key("scaffold").w_full().h_full().fill(k.c.bg_base).child(main).pl(left).pr(right);
        }

        let tabs = (compact && keyboard == 0.0)
            .then(|| navigation.take())
            .flatten()
            .map(|bar| bar.render(k, false, Some(width - left - right), reduced_transparency, touch).pb(bottom));
        let inset = if tabs.is_some() { 0.0 } else { bottom.max(keyboard) };
        let mut body = col()
            .key("scaffold-body")
            .role("main")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(self.body.w_full().grow(1.0).min_h(0.0));
        let floats = self.floating.is_some();
        if let Some(fab) = self.floating {
            body = body.child(fab.build(k).key("scaffold-fab").pin(None, None, Some(16.0), Some(16.0)));
        }
        if let Some(cards) = self.toasts {
            let edge = if compact { 16.0 } else { 24.0 };
            let above = if floats { 16.0 + 56.0 + 12.0 } else { edge };
            body = body.child(if compact {
                cards.pin(Some(edge), None, Some(edge), Some(above))
            } else {
                cards.w(crate::overlays::toast::queue::WIDE_CARD).pin(None, None, Some(edge), Some(above))
            });
        }
        let mut main = col()
            .key("scaffold-main")
            .h_full()
            .grow(1.0)
            .min_w(0.0)
            .pt(if has_header || overlay_top { 0.0 } else { top })
            .pb(inset);
        if overlay_top {
            main = main.child(body).children(
                self.top
                    .map(|bar| bar.render(k, reduced_transparency).pt(top).pin(Some(0.0), Some(0.0), Some(0.0), None)),
            );
        } else {
            main = main.children(self.top.map(|bar| bar.render(k, reduced_transparency).pt(top))).child(body);
        }
        let main = main.children(self.bottom.map(|bar| bar.w_full())).children(tabs);
        row()
            .key("scaffold")
            .w_full()
            .h_full()
            .fill(k.c.bg_base)
            .children(
                navigation
                    .filter(|_| has_sidebar)
                    .map(|bar| bar.render(k, true, None, reduced_transparency, touch).pt(top).pb(bottom)),
            )
            .child(main)
            .pl(left)
            .pr(right)
    }
}
