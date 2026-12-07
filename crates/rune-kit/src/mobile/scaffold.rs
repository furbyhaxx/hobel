use std::rc::Rc;

use rune::{Align, Cursor, Cx, El, GridTrack, Icon, Orientation, ScrollSpec, Transition, Tx, col, icon, row, text};

use super::widgets::FloatingActionButton;
use crate::{Acts, ControlSize, Kit};

/// A title bar with a back button and optional actions on either side.
pub struct TopAppBar {
    title: String,
    back: Option<(String, Acts)>,
    leading: Vec<El>,
    trailing: Vec<El>,
}

impl TopAppBar {
    /// Creates a bar with a title. Supply translated titles and action labels from the app.
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), back: None, leading: Vec::new(), trailing: Vec::new() }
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
        let back = self.back.map(|(label, act)| {
            let m = k.icon_button_metrics(ControlSize::Regular);
            let size = if super::touch_metrics(k) { m.size.max(44.0) } else { m.size };
            let button = row()
                .key("app-bar-back")
                .size(size, size)
                .center()
                .radius(m.radius)
                .role("button")
                .label(label)
                .cursor(Cursor::Pointer)
                .child(icon(&crate::glyphs::CHEVRON_LEFT, m.icon).mirror_in_rtl().color(k.c.icon_base).a11y_hidden());
            act.apply(k.focus_ring(k.interactive(button), 2.0, -2.0), true)
        });
        let line = row()
            .w_full()
            .min_h(if super::touch_metrics(k) { 56.0 } else { 48.0 })
            .px(12.0)
            .gap(8.0)
            .items_center()
            .children(back)
            .children(self.leading)
            .child(
                text(self.title)
                    .key("app-bar-title")
                    .role("heading")
                    .font(k.ty.body_medium)
                    .color(k.c.text_base)
                    .truncate()
                    .grow(1.0),
            )
            .children(self.trailing);
        col().key("top-app-bar").role("banner").w_full().fill(k.c.layer_01).child(line)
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
    destinations: Vec<NavDestination>,
    select: Option<Select<S>>,
}

impl<S: 'static> NavigationBar<S> {
    /// Creates a navigation landmark with an accessible `label` and the selected destination ID.
    pub fn new(label: impl Into<String>, selected: impl Into<String>) -> Self {
        Self { label: label.into(), selected: selected.into(), destinations: Vec::new(), select: None }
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
        self.render(k, false, None)
    }

    fn render(self, k: &Kit, sidebar: bool, width: Option<f32>) -> El {
        let orientation = if sidebar { Orientation::Vertical } else { Orientation::Horizontal };
        let compact_min = 48.0 * self.destinations.len() as f32;
        let tabs = if sidebar {
            col().gap(4.0).padding(8.0)
        } else {
            let tracks = vec![GridTrack::new(48.0, 1.0); self.destinations.len()];
            match width {
                Some(w) => row().w(w.max(compact_min)).grid_columns(&tracks),
                None => row().w_full().grid_columns(&tracks),
            }
        };
        let mut tabs = tabs.key("destination-tabs").role("tablist").label(self.label.clone()).orientation(orientation);
        if self.select.is_some() && self.destinations.iter().any(|item| item.id == self.selected) {
            tabs = tabs.focus_group();
        }
        for item in self.destinations {
            let active = item.id == self.selected;
            let color = if active { k.c.text_accent } else { k.c.text_base };
            let ink = if active { k.c.icon_accent } else { k.c.icon_muted };
            let badge = item.badge.as_ref().map(|value| {
                text(value.clone())
                    .font(k.ty.small_medium)
                    .color(k.c.info.fg)
                    .fill(k.c.info.bg)
                    .px(5.0)
                    .radius(k.radius.xl)
                    .a11y_hidden()
            });
            let glyph = icon(item.icon, 20.0).color(ink).a11y_hidden();
            let label = text(item.label.clone())
                .font(if sidebar { k.ty.ui_medium } else { k.ty.small_medium })
                .color(color)
                .truncate()
                .a11y_hidden();
            let tile = if sidebar {
                row()
                    .w_full()
                    .min_h(48.0)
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
                    .min_h(60.0)
                    .center()
                    .gap(3.0)
                    .px(4.0)
                    .child(symbol)
                    .child(label.w_full().align(Align::Center))
            };
            let tile = tile
                .key(item.id.clone())
                .role("tab")
                .label(item.label)
                .description(item.badge.unwrap_or_default())
                .checked(active)
                .focus_selected(active)
                .radius(k.radius.lg);
            let tile = if active { tile.fill(k.c.layer_03) } else { tile };
            let tile = match &self.select {
                Some(select) => {
                    let select = select.clone();
                    k.focus_ring(k.interactive(tile), 2.0, -2.0).on_press_tx(move |s, tx| select(s, &item.id, tx))
                }
                None => tile.disabled(true),
            };
            tabs = tabs.child(tile);
        }
        let bar = col().role("navigation").label(self.label).fill(k.c.layer_01);
        if sidebar {
            bar.key("navigation-sidebar")
                .w(220.0)
                .h_full()
                .min_h(0.0)
                .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(tabs))
        } else {
            let bar = bar.key("navigation-bar").w_full().transition(Transition::none());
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
    breakpoint: f32,
}

impl<S: 'static> Scaffold<S> {
    /// Creates a shell for `body` with no bars.
    pub fn new(body: El) -> Self {
        Self { body, top: None, navigation: None, bottom: None, floating: None, breakpoint: 720.0 }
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

    /// Reads the window size, safe area, keyboard inset and pointer density from `cx`.
    pub fn build(self, k: &Kit, cx: &Cx<S>) -> El {
        let width = cx.window_size().0;
        let compact = width < self.breakpoint;
        let [top, right, bottom, left] = cx.safe_area();
        let keyboard = cx.keyboard_inset();
        let touch = cx.touch_controls();
        let adapted = ((compact || touch) && !super::touch_metrics(k)).then(|| k.clone().with_touch_metrics());
        let k = adapted.as_ref().unwrap_or(k);
        let has_header = self.top.is_some();
        let mut navigation = self.navigation.filter(|bar| !bar.destinations.is_empty());
        let has_sidebar = !compact && navigation.is_some();
        let tabs = (compact && keyboard == 0.0)
            .then(|| navigation.take())
            .flatten()
            .map(|bar| bar.render(k, false, Some(width - left - right)).pb(bottom));
        let inset = if tabs.is_some() { 0.0 } else { bottom.max(keyboard) };
        let mut body = col()
            .key("scaffold-body")
            .role("main")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(self.body.w_full().grow(1.0).min_h(0.0));
        if let Some(fab) = self.floating {
            body = body.child(fab.build(k).key("scaffold-fab").pin(None, None, Some(16.0), Some(16.0)));
        }
        let main = col()
            .key("scaffold-main")
            .h_full()
            .grow(1.0)
            .min_w(0.0)
            .pt(if has_header { 0.0 } else { top })
            .pb(inset)
            .children(self.top.map(|bar| bar.build(k).pt(top)))
            .child(body)
            .children(self.bottom.map(|bar| bar.w_full()))
            .children(tabs);
        row()
            .key("scaffold")
            .w_full()
            .h_full()
            .fill(k.c.bg_base)
            .children(navigation.filter(|_| has_sidebar).map(|bar| bar.render(k, true, None).pt(top).pb(bottom)))
            .child(main)
            .pl(left)
            .pr(right)
    }
}
