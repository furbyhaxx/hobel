//! Fluent drawer chrome above the shared Kit side panel.

use std::rc::Rc;

use hobel::{Edge, El, Transition, Tx, col, el, row, text};
use hobel_kit::{Kit, headless, popover};

use crate::{Button, ButtonAppearance, FluentTheme};

pub use hobel_kit::headless::{DrawerEdge, DrawerViewport};

/// A side drawer with a fixed header, scrollable body, and optional footer.
pub struct Drawer {
    key: String,
    title: String,
    close_label: String,
    edge: DrawerEdge,
    width: f32,
    body: El,
    footer: Option<El>,
}

impl Drawer {
    pub fn new(key: impl Into<String>, title: impl Into<String>, body: El) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            close_label: "Close".into(),
            edge: DrawerEdge::Right,
            width: 320.0,
            body,
            footer: None,
        }
    }

    pub fn edge(mut self, edge: DrawerEdge) -> Self {
        self.edge = edge;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn close_label(mut self, label: impl Into<String>) -> Self {
        self.close_label = label.into();
        self
    }

    pub fn footer(mut self, footer: El) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Lay out the main content with an optional drawer. Keep this layout mounted as the
    /// drawer opens and closes to preserve the identity of the main content and trigger.
    pub fn inline<S: 'static>(
        self,
        main: El,
        open: bool,
        trigger: &str,
        theme: &FluentTheme,
        on_close: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let drawer = self.behavior();
        let close = Rc::new(on_close);
        let panel = open.then(|| self.panel(theme, Rc::clone(&close)));
        drawer.inline(main, panel, trigger, move |s, tx| close(s, tx))
    }

    /// Mount above the window's content while open. The drawer keeps keyboard focus until closed.
    pub fn modal<S: 'static>(
        self,
        trigger: &str,
        viewport: DrawerViewport,
        theme: &FluentTheme,
        kit: &Kit,
        layer: &mut Vec<El>,
        on_close: impl Fn(&mut S, &mut Tx) + 'static,
    ) {
        let drawer = self.behavior();
        let direction = match self.edge {
            DrawerEdge::Left => Edge::Leading,
            DrawerEdge::Right => Edge::Trailing,
        };
        let close = Rc::new(on_close);
        let panel = self.panel(theme, Rc::clone(&close));
        let panel = kit.elevate(panel, &kit.elevation.floating);
        let scrim = el().fill(kit.c.scrim);
        let (panel, scrim) = if theme.forced_colors() {
            (panel, scrim)
        } else {
            // Fade only at the edge so the drawer keeps the covered content occluded.
            let mut slide = Transition::move_edge(direction).fade_last(0.02);
            slide.insertion.opacity = 0.0;
            slide.insertion.opacity_window = (0.0, 0.20);
            (
                panel.transition(slide).token_motion(kit.motion.overlay),
                scrim
                    .transition(Transition::opacity())
                    .token_motion(kit.motion.overlay),
            )
        };
        drawer.modal(panel, scrim, viewport, trigger, layer, move |s, tx| {
            close(s, tx)
        });
    }

    fn behavior(&self) -> headless::Drawer {
        headless::Drawer::new(&self.key, &self.title)
            .edge(self.edge)
            .width(self.width)
    }

    fn panel<S: 'static>(
        self,
        theme: &FluentTheme,
        dismiss: Rc<impl Fn(&mut S, &mut Tx) + 'static>,
    ) -> El {
        let close = Button::new(format!("{}-close", self.key), self.close_label)
            .icon(&hobel_icons::X)
            .appearance(ButtonAppearance::Subtle)
            .build(theme, move |s, tx| dismiss(s, tx));
        let header = row()
            .w_full()
            .items_center()
            .gap(6.0)
            .padding(12.0)
            .child(
                text(self.title)
                    .font(FluentTheme::SUBTITLE)
                    .color(theme.text())
                    .role("heading")
                    .grow(1.0)
                    .shrink()
                    .wrap(),
            )
            .child(close);
        col()
            .min_h(0.0)
            .min_w(0.0)
            .fill(theme.surface())
            .border(1.0, theme.stroke)
            .child(header)
            .child(popover::fit_scroll(self.body.w_full().px(12.0).pb(12.0)).grow(1.0))
            .children(
                self.footer
                    .map(|footer| col().w_full().padding(12.0).child(footer)),
            )
    }
}
