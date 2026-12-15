use std::rc::Rc;

use hobel::{Cursor, Cx, El, Icon, Label, ScrollSpec, Tx, col, el, icon, labels, row, text};

use super::{NavigationDrawerState, RouteTapPolicy};
use crate::Kit;
use crate::headless::{Drawer, DrawerEdge, DrawerViewport};

const EDGE_GAP: f32 = 20.0;
const ROW_HEIGHT: f32 = 48.0;

type Access<S> = dyn Fn(&mut S) -> &mut NavigationDrawerState;
type Activate<S> = dyn Fn(&mut S, &mut Tx);

/// An actionable route in the drawer, with optional artwork and an active state.
pub struct NavigationDrawerItem<S> {
    id: String,
    label: String,
    glyph: Option<&'static Icon>,
    active: bool,
    policy: RouteTapPolicy,
    activate: Box<Activate<S>>,
}

impl<S: 'static> NavigationDrawerItem<S> {
    /// Creates a route. Its ID must be unique within the drawer.
    pub fn new(id: impl Into<String>, label: impl Into<String>, activate: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            glyph: None,
            active: false,
            policy: RouteTapPolicy::CloseDrawer,
            activate: Box::new(activate),
        }
    }

    /// Adds a leading glyph.
    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// Marks the route as active.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Sets whether activating this route dismisses the drawer (the default).
    pub fn tap_policy(mut self, policy: RouteTapPolicy) -> Self {
        self.policy = policy;
        self
    }

    fn render(self, k: &Kit, key: &str, contextual: bool, access: &Rc<Access<S>>) -> El {
        let Self { id, label, glyph, active, policy, activate } = self;
        let access = Rc::clone(access);
        let ink = if active { k.c.text_accent } else { k.c.text_base };
        let item = row()
            .w_full()
            .min_h(ROW_HEIGHT)
            .center_y()
            .gap(8.0)
            .px(16.0)
            .pl(if contextual { 32.0 } else { 16.0 })
            .children(glyph.map(|glyph| icon(glyph, 20.0).color(ink).a11y_hidden()))
            .child(text(label.clone()).min_w(0.0).truncate().font(k.ty.body).color(ink).a11y_hidden())
            .key(format!("{key}-route-{id}"))
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .on_press_tx(move |s, tx| {
                if policy == RouteTapPolicy::CloseDrawer {
                    access(s).close();
                }
                activate(s, tx);
            });
        k.focus_ring(k.interactive(item), 2.0, -2.0)
    }
}

/// A left-side modal drawer with a fixed close header and footer around one scrolling route list.
///
/// Build with the page the drawer covers. It is made inert while the drawer is mounted, and the
/// drawer returns focus to `return_focus` when dismissed.
pub struct NavigationDrawer<'a, S> {
    key: String,
    title: String,
    state: &'a NavigationDrawerState,
    return_focus: &'a str,
    access: Rc<Access<S>>,
    edge_gap: f32,
    min_w: f32,
    routes: Vec<NavigationDrawerItem<S>>,
    contextual: Vec<NavigationDrawerItem<S>>,
    footer: Option<El>,
}

impl<'a, S: 'static> NavigationDrawer<'a, S> {
    /// Creates a drawer bound to application state. `return_focus` is the opener's element key.
    pub fn new(
        key: impl Into<String>,
        title: impl Into<String>,
        state: &'a NavigationDrawerState,
        return_focus: &'a str,
        access: impl Fn(&mut S) -> &mut NavigationDrawerState + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            state,
            return_focus,
            access: Rc::new(access),
            edge_gap: EDGE_GAP,
            min_w: 0.0,
            routes: Vec::new(),
            contextual: Vec::new(),
            footer: None,
        }
    }

    /// Sets the reserved scrim at the right edge (20 points by default).
    pub fn edge_gap(mut self, points: f32) -> Self {
        if points.is_finite() {
            self.edge_gap = points.max(0.0);
        }
        self
    }

    /// Sets a minimum panel width, bounded by the usable window width.
    pub fn min_width(mut self, points: f32) -> Self {
        if points.is_finite() {
            self.min_w = points.max(0.0);
        }
        self
    }

    /// Appends a top-level route above the contextual destinations.
    pub fn route(mut self, item: NavigationDrawerItem<S>) -> Self {
        self.routes.push(item);
        self
    }

    /// Appends a destination belonging to the active route, in the same scroller as the routes.
    pub fn contextual_item(mut self, item: NavigationDrawerItem<S>) -> Self {
        self.contextual.push(item);
        self
    }

    /// Sets the fixed content below the route scroller.
    pub fn footer(mut self, footer: El) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Returns the page and mounts the open drawer in the window's overlay layer.
    pub fn build(self, page: El, k: &Kit, cx: &mut Cx<S>) -> El {
        if !self.state.is_open() {
            return page;
        }
        let Self { key, title, return_focus, access, edge_gap, min_w, routes, contextual, footer, .. } = self;
        let close = Rc::clone(&access);
        let header = row()
            .w_full()
            .min_h(ROW_HEIGHT)
            .px(16.0)
            .gap(8.0)
            .center_y()
            .key(format!("{key}-close"))
            .role("button")
            .label(labels::label(Label::Close))
            .focusable(true)
            .press_on_return()
            .autofocus()
            .cursor(Cursor::Pointer)
            .child(
                text(title.clone())
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate()
                    .font(k.ty.body_medium)
                    .color(k.c.text_base)
                    .a11y_hidden(),
            )
            .child(icon(k.glyph.close, 20.0).color(k.c.icon_base).a11y_hidden())
            .on_press(move |s| close(s).close());
        let routes = col()
            .key(format!("{key}-routes"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .children(routes.into_iter().map(|item| item.render(k, &key, false, &access)))
            .children(contextual.into_iter().map(|item| item.render(k, &key, true, &access)));
        let panel = col()
            .min_h(0.0)
            .fill(k.c.bg_base)
            .child(k.focus_ring(k.interactive(header), 2.0, -2.0))
            .child(routes)
            .children(footer.map(|footer| col().w_full().child(footer)));
        let width = (cx.window_size().0 - edge_gap).max(min_w);
        let mut layer = Vec::with_capacity(2);
        Drawer::new(key, title).edge(DrawerEdge::Left).width(width).modal(
            panel,
            el().fill(k.c.scrim),
            DrawerViewport::from_context(cx),
            return_focus,
            &mut layer,
            move |s, _| access(s).close(),
        );
        for overlay in layer {
            cx.push_overlay(overlay);
        }
        page.inert()
    }
}
