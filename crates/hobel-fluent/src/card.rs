//! Fluent surface slots and card interaction.

use hobel::{Anim, Cursor, El, Tx};
use hobel_kit::headless;

use crate::{FluentTheme, Panel};

/// A surface for one subject. Content appears in preview, header, body and footer order.
/// Use `build` for a card with its own controls. Use `build_action` for a single action.
pub struct Card {
    key: String,
    label: String,
    preview: Option<El>,
    header: Option<El>,
    body: Option<El>,
    footer: Option<El>,
}

impl Card {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            preview: None,
            header: None,
            body: None,
            footer: None,
        }
    }

    pub fn preview(mut self, content: El) -> Self {
        self.preview = Some(content);
        self
    }

    pub fn header(mut self, content: El) -> Self {
        self.header = Some(content);
        self
    }

    pub fn body(mut self, content: El) -> Self {
        self.body = Some(content);
        self
    }

    pub fn footer(mut self, content: El) -> Self {
        self.footer = Some(content);
        self
    }

    /// Child controls participate in the surrounding Tab order.
    pub fn build(self, theme: &FluentTheme) -> El {
        let label = self.label.clone();
        self.surface(theme).role("group").label(label)
    }

    /// The entire card is one named button. Use noninteractive content for its slots.
    pub fn build_action<S: 'static>(
        self,
        theme: &FluentTheme,
        action: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let label = self.label.clone();
        let mut visual = self
            .surface(theme)
            .cursor(Cursor::Pointer)
            .hover_group_pointer()
            .focus_ring(2.0, -2.0, theme.focus());
        if theme.forced_colors() {
            // Slot content keeps its own ink, so leave the forced-color surface behind it.
            visual = visual
                .outline(0.0, 0.0, hobel::Color::TRANSPARENT)
                .border(1.0, theme.stroke)
                .hover_border(theme.accent())
                .press_border(theme.focus())
                .hover_motion(Anim::INSTANT, Anim::INSTANT)
                .press_motion(Anim::INSTANT, Anim::INSTANT);
        } else {
            visual = visual.hover_fill(theme.hover).press_fill(theme.pressed);
        }
        headless::Button::new(visual)
            .label(label)
            .on_press_tx(action)
            .build()
    }

    fn surface(self, theme: &FluentTheme) -> El {
        Panel::surface(theme)
            .key(self.key)
            .w_full()
            .min_w(0.0)
            .padding(16.0)
            .gap(10.0)
            .children(self.preview)
            .children(self.header)
            .children(self.body)
            .children(self.footer)
    }
}
