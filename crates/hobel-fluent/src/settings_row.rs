//! A wrapping Fluent settings row with a single trailing action or a full-row command.
use crate::FluentTheme;
use hobel::{El, Icon, Tx, col, icon, row, text};
use hobel_kit::headless;

pub struct SettingsRow<'a> {
    label: &'a str,
    description: &'a str,
    symbol: Option<&'static Icon>,
    unavailable: bool,
}

impl<'a> SettingsRow<'a> {
    pub fn new(symbol: &'static Icon, label: &'a str, description: &'a str) -> Self {
        Self {
            label,
            description,
            symbol: Some(symbol),
            unavailable: false,
        }
    }
    /// A label and description without a leading glyph.
    pub fn plain(label: &'a str, description: &'a str) -> Self {
        Self {
            label,
            description,
            symbol: None,
            unavailable: false,
        }
    }

    pub fn description(mut self, description: &'a str) -> Self {
        self.description = description;
        self
    }

    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.symbol = Some(icon);
        self
    }

    /// Dim the description and mark the row unavailable. The caller configures its trailing control.
    pub fn unavailable(mut self, unavailable: bool) -> Self {
        self.unavailable = unavailable;
        self
    }
    pub fn content(&self, theme: &FluentTheme, trailing: El) -> El {
        let ink = if self.unavailable {
            theme.disabled_text
        } else {
            theme.text
        };
        let sub = if self.unavailable {
            theme.disabled_text
        } else {
            theme.secondary_text
        };
        let base = row()
            .w_full()
            .min_h(66.0)
            .px(18.0)
            .py(8.0)
            .gap(16.0)
            .center_y()
            .radius(5.0)
            .fill(theme.surface)
            .children(self.symbol.map(|symbol| {
                icon(symbol, 20.0)
                    .color(ink)
                    .group_color(theme.button_active_text)
                    .a11y_hidden()
            }))
            .child(
                col()
                    .min_w(0.0)
                    .grow(1.0)
                    .shrink()
                    .child(
                        text(self.label)
                            .font(FluentTheme::BODY)
                            .color(ink)
                            .group_color(theme.button_active_text)
                            .wrap(),
                    )
                    .children((!self.description.is_empty()).then(|| {
                        text(self.description)
                            .font(FluentTheme::CAPTION)
                            .color(sub)
                            .group_color(theme.button_active_text)
                            .wrap()
                    })),
            )
            .child(trailing);
        if theme.forced_colors {
            base.outline(1.0, -1.0, theme.stroke)
        } else {
            base
        }
    }
    pub fn action<S: 'static>(
        &self,
        key: impl Into<String>,
        theme: &FluentTheme,
        action: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let visual = self
            .content(
                theme,
                icon(&hobel_icons::CHEVRON_RIGHT, 14.0)
                    .color(theme.text)
                    .group_color(theme.button_active_text)
                    .a11y_hidden(),
            )
            .key(key.into())
            .hover_group_pointer()
            .hover_fill(theme.hover)
            .press_fill(theme.pressed)
            .focus_ring(2.0, -2.0, theme.focus);
        let visual = if self.unavailable {
            visual
        } else {
            visual.cursor(hobel::Cursor::Pointer)
        };
        headless::Button::new(visual)
            .label(self.label)
            .disabled(self.unavailable)
            .on_press_tx(action)
            .build()
    }
}
