//! An avatar with identifying text and optional presence.

use hobel::{El, col, row, text};
use hobel_kit::Kit;

use crate::{Avatar, FluentTheme};

/// A named person with supporting text. The avatar is decorative within the persona.
pub struct Persona<'a> {
    avatar: Avatar<'a>,
    lines: Vec<&'a str>,
    presence_only: bool,
}

impl<'a> Persona<'a> {
    pub fn new(avatar: Avatar<'a>) -> Self {
        Self {
            avatar,
            lines: Vec::new(),
            presence_only: false,
        }
    }

    pub fn detail(mut self, line: &'a str) -> Self {
        self.lines.push(line);
        self
    }

    /// Swap the photo or initials for a small presence marker.
    pub fn presence_only(mut self, only: bool) -> Self {
        self.presence_only = only;
        self
    }

    pub fn build(self, theme: &FluentTheme, kit: &Kit) -> El {
        let name = self.avatar.name;
        let presence = self.avatar.availability();
        let mark = if self.presence_only {
            presence.map(|status| status.visual(16.0, theme))
        } else {
            Some(self.avatar.build(theme, kit).a11y_hidden())
        };
        let details: Vec<_> = self
            .lines
            .into_iter()
            .chain(presence.map(|status| status.label()))
            .filter(|line| !line.trim().is_empty())
            .collect();
        let labels = col()
            .grow(1.0)
            .min_w(0.0)
            .gap(2.0)
            .child(
                text(name)
                    .font(FluentTheme::BODY)
                    .color(theme.text())
                    .wrap()
                    .a11y_hidden(),
            )
            .children(details.iter().map(|line| {
                text(*line)
                    .font(FluentTheme::CAPTION)
                    .color(theme.secondary_text())
                    .wrap()
                    .a11y_hidden()
            }));
        row()
            .w_full()
            .min_w(0.0)
            .items_center()
            .gap(10.0)
            .role("group")
            .label(name)
            .description(details.join(", "))
            .children(mark)
            .child(labels)
    }
}
