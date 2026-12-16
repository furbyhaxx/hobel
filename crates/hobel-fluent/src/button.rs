//! Fluent action buttons built on Hobel Kit's headless button behavior.

use hobel::{Anim, Color, El, Icon, Tx, col, icon, row, text};
use hobel_kit::headless;

use crate::FluentTheme;

/// The visual emphasis of a Fluent action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonAppearance {
    Primary,
    #[default]
    Secondary,
    Outline,
    Subtle,
    Transparent,
}

/// An action with a visible label and an optional leading icon.
pub struct Button {
    appearance: ButtonAppearance,
    disabled: bool,
    icon: Option<&'static Icon>,
    icon_only: bool,
    key: String,
    label: String,
}

impl Button {
    /// Use a stable key and a short action label.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            appearance: ButtonAppearance::Secondary,
            disabled: false,
            icon: None,
            icon_only: false,
            key: key.into(),
            label: label.into(),
        }
    }

    pub fn appearance(mut self, appearance: ButtonAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub(crate) fn icon_only(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self.icon_only = true;
        self
    }

    /// Builds an action invokable by pointer, keyboard, and assistive technology.
    pub fn build<S: 'static>(
        self,
        theme: &FluentTheme,
        action: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        self.build_action(theme, action, None)
    }

    fn build_action<S: 'static>(
        self,
        theme: &FluentTheme,
        action: impl Fn(&mut S, &mut Tx) + 'static,
        support: Option<String>,
    ) -> El {
        let clear = Color::TRANSPARENT;
        let (fill, ink, stroke, hover, pressed) = match self.appearance {
            ButtonAppearance::Primary => (
                theme.accent,
                theme.on_accent,
                clear,
                theme.accent_hover,
                theme.accent_pressed,
            ),
            ButtonAppearance::Secondary => (
                theme.button_fill,
                theme.button_text,
                theme.stroke,
                theme.hover,
                theme.pressed,
            ),
            ButtonAppearance::Outline => {
                (clear, theme.text, theme.stroke, theme.hover, theme.pressed)
            }
            ButtonAppearance::Subtle => (clear, theme.text, clear, theme.hover, theme.pressed),
            ButtonAppearance::Transparent => (
                clear,
                theme.secondary_text,
                clear,
                theme.hover,
                theme.pressed,
            ),
        };
        let (fill, ink, stroke) = if self.disabled {
            (theme.disabled_fill, theme.disabled_text, clear)
        } else {
            (fill, ink, stroke)
        };
        let mut visual = row()
            .key(self.key)
            .min_h(theme.scaled_height(theme.control_height()))
            .px(12.0)
            .py(4.0)
            .gap(6.0)
            .center()
            .radius(4.0)
            .fill(fill)
            .outline(1.0, -1.0, stroke)
            .focus_ring(2.0, 2.0, theme.focus);
        let mut label = text(self.label.clone())
            .font(theme.scaled_text(theme.body_style()))
            .color(ink)
            .a11y_hidden();
        let mut support_label = support.as_ref().map(|support| {
            text(support.clone())
                .font(theme.scaled_text(FluentTheme::CAPTION))
                .color(ink)
                .wrap()
                .a11y_hidden()
        });
        let mut glyph = self
            .icon
            .map(|glyph| icon(glyph, 16.0).color(ink).a11y_hidden());
        if !self.disabled {
            let active_ink = if self.appearance == ButtonAppearance::Primary {
                theme.on_active_accent
            } else {
                theme.button_active_text
            };
            visual = visual
                .cursor(hobel::Cursor::Pointer)
                .hover_group_pointer()
                .hover_fill(hover)
                .press_fill(pressed)
                .press_color(active_ink);
            if theme.immediate_presence() {
                visual = visual
                    .hover_motion(Anim::INSTANT, Anim::INSTANT)
                    .press_motion(Anim::INSTANT, Anim::INSTANT);
            }
            label = label.group_color(active_ink);
            support_label = support_label.map(|el| el.group_color(active_ink));
            glyph = glyph.map(|el| el.group_color(active_ink));
        }
        if let Some(support_label) = support_label {
            visual = visual
                .min_h(theme.scaled_height(48.0))
                .min_w(0.0)
                .py(8.0)
                .justify_start()
                .children(glyph)
                .child(
                    col()
                        .min_w(0.0)
                        .shrink()
                        .child(label.wrap())
                        .child(support_label),
                );
        } else if self.icon_only {
            visual = visual.px(8.0).children(glyph);
        } else {
            visual = visual.children(glyph).child(label);
        }
        let button = headless::Button::new(visual)
            .label(self.label)
            .disabled(self.disabled)
            .on_press_tx(action)
            .build();
        match support {
            Some(support) => button.description(support),
            None => button,
        }
    }
}

/// One action with supporting text that is exposed as its accessible description.
pub struct CompoundButton {
    button: Button,
    support: String,
}

impl CompoundButton {
    /// Use a configured Fluent button for the action label, appearance and icon.
    pub fn new(button: Button, support: impl Into<String>) -> Self {
        Self {
            button,
            support: support.into(),
        }
    }

    pub fn build<S: 'static>(
        self,
        theme: &FluentTheme,
        action: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        self.button.build_action(theme, action, Some(self.support))
    }
}
