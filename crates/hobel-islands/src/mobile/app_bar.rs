use super::{Handler, button};
use crate::IslandsTheme;
use hobel::{Cx, El, Icon, TextStyle, Tx, col, el, icon, row, text};
use hobel_icons::{CHEVRON_LEFT, MENU, MORE_HORIZONTAL, SEARCH};
use hobel_kit::ProgressCircle;
use std::rc::Rc;

/// Actions sent by the workspace header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoneAppBarAction {
    /// Open the navigation drawer.
    Drawer,
    /// Return to the previous screen.
    Back,
    /// Open search.
    Search,
    /// Inspect context usage.
    Context,
    /// Show additional actions.
    Overflow,
}

/// A 52-point header. The drawer trigger's focus key is `<key>-drawer`.
pub struct PhoneAppBar<S> {
    key: String,
    title: String,
    eyebrow: Option<String>,
    usage: f32,
    attention: bool,
    back: bool,
    overflow: bool,
    window_top: bool,
    handle: Rc<Handler<S, PhoneAppBarAction>>,
}

impl<S: 'static> PhoneAppBar<S> {
    /// `usage` is the fraction of context in use, from zero to one.
    pub fn new(
        key: impl Into<String>,
        title: impl Into<String>,
        usage: f32,
        handle: impl Fn(&mut S, PhoneAppBarAction, &mut Tx) + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            eyebrow: None,
            usage: usage.clamp(0.0, 1.0),
            attention: false,
            back: false,
            overflow: false,
            window_top: true,
            handle: Rc::new(handle),
        }
    }

    /// Adds a muted line above the title.
    pub fn eyebrow(mut self, label: impl Into<String>) -> Self {
        self.eyebrow = Some(label.into());
        self
    }
    /// Marks unread activity in navigation.
    pub fn attention(mut self, show: bool) -> Self {
        self.attention = show;
        self
    }
    /// Adds the back action after the drawer trigger.
    pub fn back(mut self, show: bool) -> Self {
        self.back = show;
        self
    }
    /// Adds the trailing menu.
    pub fn overflow(mut self, show: bool) -> Self {
        self.overflow = show;
        self
    }
    /// Set false inside a parent that already reserves the status bar.
    pub fn window_top(mut self, top: bool) -> Self {
        self.window_top = top;
        self
    }

    /// Builds the header, keeping all actions in reach even when the title truncates.
    pub fn build(self, theme: &IslandsTheme, cx: &Cx<S>) -> El {
        use PhoneAppBarAction::*;
        let theme = theme.with_context(cx);
        let k = theme.kit();
        let t = theme.tokens();
        let key = self.key;
        let action = |suffix: &str, label: &str, content: El, event| {
            let send = self.handle.clone();
            button(&k, format!("{key}-{suffix}"), label, content)
                .on_press_tx(move |s, tx| send(s, event, tx))
        };
        let glyph = |i: &'static Icon| icon(i, 20.0).color(t.text_primary);
        let mut drawer = action("drawer", "Open navigation", glyph(&MENU), Drawer);
        if self.attention {
            drawer = drawer.description("Needs attention").child(
                el().absolute(29.0, 8.0)
                    .size(7.0, 7.0)
                    .radius(4.0)
                    .fill(t.warn)
                    .a11y_hidden(),
            );
        }
        let ink = if self.usage >= 0.9 {
            t.danger
        } else if self.usage >= 0.7 {
            t.warn
        } else {
            t.ok
        };
        let ring = ProgressCircle::new(self.usage)
            .size(22.0)
            .color(ink)
            .build(&k);
        let usage = format!("Context usage: {:.0}%", self.usage * 100.0);
        let scale = theme
            .text_scale()
            .min(if self.eyebrow.is_some() { 1.35 } else { 2.0 });
        let title = col()
            .min_w(0.0)
            .grow(1.0)
            .shrink()
            .children(self.eyebrow.map(|s| {
                text(s)
                    .truncate()
                    .font(TextStyle {
                        size: 11.0 * scale,
                        line_height: 15.0 * scale,
                        ..k.ty.small_medium
                    })
                    .color(t.text_muted)
            }))
            .child(
                text(self.title)
                    .truncate()
                    .font(TextStyle {
                        size: 17.0 * scale,
                        line_height: 22.0 * scale,
                        ..k.ty.body_medium
                    })
                    .color(t.text_primary),
            );
        let content = row()
            .w_full()
            .h(theme.metrics().app_bar_height)
            .center_y()
            .child(drawer)
            .children(
                self.back
                    .then(|| action("back", "Back", glyph(&CHEVRON_LEFT), Back)),
            )
            .child(title)
            .child(action("search", "Search", glyph(&SEARCH), Search))
            .child(action("context", &usage, ring, Context))
            .children(self.overflow.then(|| {
                action(
                    "overflow",
                    "More actions",
                    glyph(&MORE_HORIZONTAL),
                    Overflow,
                )
            }));
        col()
            .key(key)
            .w_full()
            .fill(t.layer_1)
            .pt(if self.window_top {
                cx.safe_area()[0]
            } else {
                0.0
            })
            .child(content)
    }
}
