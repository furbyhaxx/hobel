//! Inline Fluent status and optional actions.

use hobel::{Color, Cx, El, Icon, LiveRegion, Tx, col, el, icon, row, text};
use hobel_icons as glyphs;
use hobel_kit::headless;

use crate::{FluentTheme, NoticeIntent};

type Dismiss = Box<dyn FnOnce(El) -> El>;

/// An inline notification. Its owner controls whether it is present.
pub struct InfoBar {
    key: String,
    title: String,
    body: Option<String>,
    intent: NoticeIntent,
    action: Option<El>,
    dismiss: Option<Dismiss>,
}

/// The Fluent 2 name for the inline status surface.
pub type MessageBar = InfoBar;

impl InfoBar {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            body: None,
            intent: NoticeIntent::Info,
            action: None,
            dismiss: None,
        }
    }

    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn intent(mut self, intent: NoticeIntent) -> Self {
        self.intent = intent;
        self
    }

    pub fn action(mut self, action: El) -> Self {
        self.action = Some(action);
        self
    }

    /// Attach an accessible close button. Remove the bar from the next view in this callback.
    pub fn on_dismiss<S: 'static>(mut self, dismiss: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.dismiss = Some(Box::new(move |visual| close_button(visual, dismiss, None)));
        self
    }

    /// Use the measured bar width to place actions beside or below the message.
    pub fn build<S>(self, theme: &FluentTheme, cx: &Cx<S>) -> El {
        let [width, _] = cx
            .layout_size(&self.key)
            .unwrap_or_else(|| [cx.window_size().0, 0.0]);
        let inline = width >= 456.0 * cx.system_text_scale().max(1.0);
        let status_ink = intent_color(self.intent, theme);
        let surface = theme.surface();
        let fill = if theme.forced_colors() {
            surface
        } else {
            surface.mix(status_ink, 0.065)
        };
        let border = if theme.forced_colors() {
            theme.text()
        } else {
            surface.mix(status_ink, 0.24)
        };
        let status = message(
            &self.title,
            self.body.as_deref(),
            self.intent,
            theme,
            Some(self.intent.inline_region()),
        );
        let line = row()
            .min_w(0.0)
            .gap(8.0)
            .items_start()
            .child(status.grow(1.0))
            .children(
                self.dismiss
                    .map(|bind| bind(close_visual(format!("{}-dismiss", self.key), theme))),
            );
        let content = if inline {
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(line.grow(1.0))
                .children(self.action)
        } else {
            col()
                .w_full()
                .items_start()
                .gap(8.0)
                .child(line.w_full())
                .children(self.action.map(|action| row().pl(26.0).child(action)))
        };
        col()
            .key(self.key)
            .w_full()
            .min_w(0.0)
            .padding(10.0)
            .radius(6.0)
            .fill(fill)
            .outline(1.0, -1.0, border)
            .child(content)
    }
}

pub(crate) fn message(
    title: &str,
    body: Option<&str>,
    intent: NoticeIntent,
    theme: &FluentTheme,
    live: Option<LiveRegion>,
) -> El {
    let visible_copy = |label, ink, font| {
        let copy = text(label).font(font).color(ink).wrap().w_full();
        if live.is_some() {
            copy.a11y_hidden()
        } else {
            copy
        }
    };
    let mut status = col()
        .key("message")
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(visible_copy(
            title,
            theme.text(),
            hobel::TextStyle::new(14.0, 600.0).lh(20.0),
        ))
        .children(body.map(|body| visible_copy(body, theme.secondary_text(), FluentTheme::BODY)));
    if let Some(live) = live {
        let role = if live == LiveRegion::Assertive {
            "alert"
        } else {
            "status"
        };
        status = status
            .role(role)
            .live_region(live)
            .label(title)
            .description(body.unwrap_or_default());
    }
    row()
        .min_w(0.0)
        .gap(10.0)
        .items_start()
        .child(
            el().size(16.0, 20.0)
                .center()
                .child(icon(intent_icon(intent), 16.0).color(intent_color(intent, theme)))
                .a11y_hidden(),
        )
        .child(status)
}

pub(crate) fn intent_icon(intent: NoticeIntent) -> &'static Icon {
    match intent {
        NoticeIntent::Info => &glyphs::INFO,
        NoticeIntent::Success => &glyphs::CHECK_CIRCLE_2,
        NoticeIntent::Warning => &glyphs::ALERT_TRIANGLE,
        NoticeIntent::Error => &glyphs::X_CIRCLE,
    }
}

pub(crate) fn intent_color(intent: NoticeIntent, theme: &FluentTheme) -> Color {
    if theme.forced_colors() {
        return theme.text();
    }
    let dark = theme.surface().luminance() < 0.18;
    let value = match (intent, dark) {
        (NoticeIntent::Info, _) => return theme.text().mix(theme.accent(), 0.7),
        (NoticeIntent::Success, false) => "#107c10",
        (NoticeIntent::Success, true) => "#6ccb5f",
        (NoticeIntent::Warning, false) => "#8a4700",
        (NoticeIntent::Warning, true) => "#ffb347",
        (NoticeIntent::Error, false) => "#c42b1c",
        (NoticeIntent::Error, true) => "#ff938a",
    };
    hobel::color::hex(value).unwrap_or_else(|| theme.text())
}

pub(crate) fn close_visual(key: String, theme: &FluentTheme) -> El {
    el().key(key)
        .size(28.0, 28.0)
        .center()
        .radius(4.0)
        .cursor(hobel::Cursor::Pointer)
        .hover_group_pointer()
        .hover_fill(theme.hover)
        .press_fill(theme.pressed)
        .focus_ring(2.0, -1.0, theme.focus())
        .child(
            icon(&glyphs::X, 14.0)
                .color(theme.text())
                .group_color(theme.button_active_text)
                .a11y_hidden(),
        )
}

pub(crate) fn close_button<S: 'static>(
    visual: El,
    dismiss: impl Fn(&mut S, &mut Tx) + 'static,
    label: Option<String>,
) -> El {
    headless::Button::new(visual)
        .label(label.unwrap_or_else(|| hobel::labels::label(hobel::Label::Close)))
        .on_press_tx(dismiss)
        .build()
}
