//! Fluent title treatments for Kit's top-level command menus.

use hobel::{Cx, El, text};
use hobel_kit::{CommandSet, headless};

pub use headless::{CommandMenuItem, MenuBarState, MenuGroup};

use crate::{FluentTheme, command_bar::tile};

pub struct MenuBar<'a, S>(headless::MenuBar<'a, S>);

impl<'a, S: 'static> MenuBar<'a, S> {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        commands: &'a CommandSet<S>,
    ) -> Self {
        Self(headless::MenuBar::new(key, label, commands))
    }

    pub fn group(mut self, group: MenuGroup<'a>) -> Self {
        self.0 = self.0.group(group);
        self
    }

    pub fn build(
        self,
        app: &S,
        cx: &Cx<S>,
        theme: &FluentTheme,
        layer: &mut Vec<El>,
        model: &MenuBarState,
        lens: impl for<'s> Fn(&'s mut S) -> &'s mut MenuBarState + 'static,
    ) -> El {
        let kit = theme.kit(cx.system_dark());
        self.0.build(app, cx, &kit, layer, (model, lens), |header| {
            let ink = if header.disabled {
                theme.disabled_text()
            } else if header.open {
                theme.selected_text()
            } else {
                theme.text()
            };
            tile(String::new(), theme, header.disabled, header.open)
                .px(10.0)
                .child(
                    text(header.label)
                        .font(FluentTheme::BUTTON)
                        .color(ink)
                        .a11y_hidden(),
                )
        })
    }
}
