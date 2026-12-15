use super::button;
use crate::{IslandsTheme, IslandsTransition};
use hobel::{Cx, El, ScrollSpec, Tx, col, el, icon, row, text};
use hobel_kit::{
    NavigationDrawerState, RouteTapPolicy,
    headless::{Drawer, DrawerEdge, DrawerViewport},
};
use std::rc::Rc;

type Access<S> = dyn Fn(&mut S) -> &mut NavigationDrawerState;

struct Route<S> {
    id: String,
    label: String,
    active: bool,
    policy: RouteTapPolicy,
    activate: Box<super::Activate<S>>,
}

/// Leading modal drawer with one shared scroller between two fixed slots.
pub struct IslandsDrawer<'a, S> {
    key: String,
    title: String,
    trigger: &'a str,
    state: &'a NavigationDrawerState,
    access: Rc<Access<S>>,
    routes: Vec<Route<S>>,
    items: Vec<Route<S>>,
    footer: Option<El>,
}

impl<'a, S: 'static> IslandsDrawer<'a, S> {
    /// `trigger` names the element to refocus on dismissal.
    pub fn new(
        key: impl Into<String>,
        title: impl Into<String>,
        state: &'a NavigationDrawerState,
        trigger: &'a str,
        access: impl Fn(&mut S) -> &mut NavigationDrawerState + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            trigger,
            state,
            access: Rc::new(access),
            routes: Vec::new(),
            items: Vec::new(),
            footer: None,
        }
    }
    /// Adds a route switcher pill. Use `KeepOpen` to replace just the destinations.
    pub fn route(
        mut self,
        id: impl Into<String>,
        label: impl Into<String>,
        active: bool,
        policy: RouteTapPolicy,
        activate: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.routes.push(Route {
            id: id.into(),
            label: label.into(),
            active,
            policy,
            activate: Box::new(activate),
        });
        self
    }
    /// Adds a full-width destination belonging to the current route.
    pub fn contextual_item(
        mut self,
        id: impl Into<String>,
        label: impl Into<String>,
        active: bool,
        policy: RouteTapPolicy,
        activate: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.items.push(Route {
            id: id.into(),
            label: label.into(),
            active,
            policy,
            activate: Box::new(activate),
        });
        self
    }
    /// Pins a footer below the route scroller.
    pub fn footer(mut self, footer: El) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Mounts the drawer above the page, making the page inert while open.
    pub fn build(self, page: El, theme: &IslandsTheme, cx: &mut Cx<S>) -> El {
        if !self.state.is_open() {
            return page;
        }
        let theme = theme.with_context(cx);
        let k = super::mobile_kit(&theme);
        let t = theme.tokens();
        let key = self.key;
        let access = self.access;
        let close = access.clone();
        let heading = row()
            .w_full()
            .center_y()
            .px(14.0)
            .gap(10.0)
            .child(icon(k.glyph.close, 20.0).color(t.text_primary))
            .child(
                text(self.title.clone())
                    .font(k.ty.body_medium)
                    .color(t.text_primary)
                    .min_w(0.0)
                    .shrink()
                    .truncate(),
            );
        let header = button(&k, format!("{key}-close"), "Close navigation", heading)
            .w_full()
            .min_h(48.0)
            .autofocus()
            .on_press_tx(move |s, tx| {
                theme.commit_presence(tx);
                close(s).close();
            });
        let render = |route: Route<S>, pill: bool| {
            let access = access.clone();
            let Route {
                id,
                label,
                active,
                policy,
                activate,
            } = route;
            let kind = if pill { "route" } else { "item" };
            let ink = if active {
                t.selection_ink
            } else {
                t.text_primary
            };
            let content = row()
                .gap(6.0)
                .px(12.0)
                .center_y()
                .children(active.then(|| icon(&hobel_icons::CHECK, 16.0).color(ink)))
                .child(
                    text(label.clone())
                        .font(k.ty.body_medium)
                        .color(ink)
                        .min_w(0.0)
                        .shrink()
                        .wrap_anywhere(),
                );
            let content = if pill { content } else { content.w_full() };
            let target = button(&k, format!("{key}-{kind}-{id}"), label, content)
                .checked(active)
                .fill(if active { t.selection } else { t.island })
                .on_press_tx(move |s, tx| {
                    if policy == RouteTapPolicy::CloseDrawer {
                        theme.commit_presence(tx);
                        access(s).close();
                    }
                    activate(s, tx);
                });
            if pill {
                target
                    .radius(22.0)
                    .max_w_frac(1.0)
                    .border(1.0, t.border_active)
            } else {
                target.w_full()
            }
        };
        let pills = row()
            .w_full()
            .flex_wrap()
            .gap(6.0)
            .children(self.routes.into_iter().map(|route| render(route, true)));
        let middle = col()
            .key(format!("{key}-routes"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .px(8.0)
            .gap(4.0)
            .scroll(ScrollSpec::default())
            .child(pills)
            .children(self.items.into_iter().map(|item| render(item, false)));
        let panel = col()
            .min_h(0.0)
            .fill(t.island)
            .transition(theme.transition(IslandsTransition::Drawer))
            .child(header)
            .child(middle)
            .children(self.footer);
        let mut layer = Vec::with_capacity(2);
        Drawer::new(key, self.title)
            .edge(DrawerEdge::Left)
            .width(cx.window_size().0 - theme.metrics().drawer_edge_gap)
            .modal(
                panel,
                el().fill(k.c.scrim)
                    .transition(theme.transition(IslandsTransition::Overlay)),
                DrawerViewport::from_context(cx),
                self.trigger,
                &mut layer,
                move |s, tx| {
                    theme.commit_presence(tx);
                    access(s).close();
                },
            );
        for overlay in layer {
            cx.push_overlay(theme.presence(overlay));
        }
        page.inert()
    }
}
