//! Navigation entries styled for a Fluent sidebar or compact bar.

use hobel::{Color, Current, El, Icon, Tx, el, icon, row, text};
use hobel_kit::headless;

use crate::FluentTheme;

/// A named navigation entry with an icon and a current-page indicator.
pub struct NavigationItem {
    key: String,
    label: String,
    icon: &'static Icon,
    current: bool,
    compact: bool,
    tint: Option<Color>,
    symbol: Option<(crate::icons::IconSet, char)>,
}

impl NavigationItem {
    pub fn new(key: impl Into<String>, label: impl Into<String>, icon: &'static Icon) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            icon,
            current: false,
            compact: false,
            tint: None,
            symbol: None,
        }
    }

    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    /// Use an icon-only layout while retaining the accessible name and tooltip.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Use a named Fluent System Icon when available. Register ICON_FONTS in the app.
    pub fn fluent_icon(mut self, set: crate::icons::IconSet, name: &str) -> Self {
        self.symbol = set.glyph(name).map(|glyph| (set, glyph));
        self
    }

    pub fn icon_color(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }

    pub fn build<S: 'static>(
        self,
        theme: &FluentTheme,
        action: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let glyph_color = if !theme.forced_colors
            && let Some(color) = self.tint
        {
            color
        } else if self.current {
            theme.selected_text()
        } else {
            theme.text()
        };
        let base = if self.current {
            theme.selected()
        } else {
            Color::TRANSPARENT
        };
        let indicator = el()
            .key("indicator")
            .token_motion(theme.selection_motion())
            .w(3.0)
            .h(16.0)
            .radius(1.5)
            .fill(if self.current {
                if theme.forced_colors {
                    theme.selected_text()
                } else {
                    theme.accent()
                }
            } else {
                Color::TRANSPARENT
            })
            .a11y_hidden();
        let mut visual = row()
            .key(self.key)
            .h(36.0)
            .gap(9.0)
            .center_y()
            .px(2.0)
            .radius(6.0)
            .fill(base)
            .cursor(hobel::Cursor::Pointer)
            .hover_fill(theme.hover)
            .press_fill(theme.pressed)
            .focus_ring(2.0, 0.0, theme.focus)
            .hover_group_pointer()
            .press_color(theme.button_active_text)
            .child(indicator)
            .child(
                self.symbol
                    .map_or_else(
                        || icon(self.icon, 18.0).color(glyph_color),
                        |(set, glyph)| set.symbol(glyph, 18.0, glyph_color),
                    )
                    .group_color(theme.button_active_text)
                    .a11y_hidden(),
            );
        if self.compact {
            visual = visual.w(48.0).gap(6.0).help(self.label.clone());
        } else {
            visual = visual.w_full().child(
                text(self.label.clone())
                    .font(FluentTheme::BODY)
                    .color(if self.current {
                        theme.selected_text()
                    } else {
                        theme.text()
                    })
                    .group_color(theme.button_active_text)
                    .shrink()
                    .truncate()
                    .a11y_hidden(),
            );
        }
        if theme.forced_colors {
            visual = visual
                .hover_motion(hobel::Anim::INSTANT, hobel::Anim::INSTANT)
                .press_motion(hobel::Anim::INSTANT, hobel::Anim::INSTANT);
        }
        let entry = headless::Button::new(visual)
            .label(self.label)
            .on_press_tx(action)
            .build();
        if self.current {
            entry.current(Current::Page)
        } else {
            entry
        }
    }
}
