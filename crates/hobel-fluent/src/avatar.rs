//! Fluent avatars and presence markers built on the Kit avatar.

use hobel::{Color, El, Icon, Image, Pixels, col, el, icon};
use hobel_icons as glyphs;
use hobel_kit::Kit;

use crate::FluentTheme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresenceKind {
    Available,
    Away,
    Busy,
    Offline,
}

/// An indicator paired with a localized description such as `"Away"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presence<'a> {
    kind: PresenceKind,
    label: &'a str,
}

impl<'a> Presence<'a> {
    pub fn new(kind: PresenceKind, label: &'a str) -> Self {
        Self { kind, label }
    }

    pub fn label(self) -> &'a str {
        self.label
    }

    pub(crate) fn visual(self, size: f32, theme: &FluentTheme) -> El {
        let (glyph, color) = match self.kind {
            PresenceKind::Available => (&glyphs::CHECK, "#107c10"),
            PresenceKind::Away => (&glyphs::CLOCK, "#f6c344"),
            PresenceKind::Busy => (&glyphs::MINUS, "#c42b1c"),
            PresenceKind::Offline => (&glyphs::X, "#666666"),
        };
        let (fill, ink) = if theme.forced_colors() {
            (theme.surface(), theme.text())
        } else {
            let fill = hobel::color::hex(color).unwrap_or_else(|| theme.accent());
            let ink = if fill.luminance() >= 0.18 {
                Color::BLACK
            } else {
                Color::WHITE
            };
            (fill, ink)
        };
        el().size(size, size)
            .center()
            .radius(size / 2.0)
            .fill(fill)
            .outline(
                1.0,
                -1.0,
                if theme.forced_colors() {
                    theme.text()
                } else {
                    fill
                },
            )
            .child(icon(glyph, size * 0.67).color(ink))
            .a11y_hidden()
    }
}

/// A person or group image. Kit keeps the initials or generic glyph visible
/// while the photo loads and when decoding fails.
pub struct Avatar<'a> {
    pub(crate) name: &'a str,
    initials: Option<&'a str>,
    image: Option<&'a Pixels>,
    presence: Option<Presence<'a>>,
    size: f32,
    group: bool,
}

impl<'a> Avatar<'a> {
    pub fn new(name: &'a str) -> Self {
        Self {
            name,
            initials: None,
            image: None,
            presence: None,
            size: 40.0,
            group: false,
        }
    }

    pub fn initials(mut self, initials: &'a str) -> Self {
        self.initials = Some(initials);
        self
    }

    pub fn image(self, image: &'a Image) -> Self {
        self.pixels(image.pixels())
    }

    pub fn pixels(mut self, image: &'a Pixels) -> Self {
        self.image = Some(image);
        self
    }

    pub fn size(mut self, diameter: f32) -> Self {
        if diameter.is_finite() && diameter > 0.0 {
            self.size = diameter;
        }
        self
    }

    pub fn group(mut self) -> Self {
        self.group = true;
        self
    }

    pub fn presence(mut self, presence: Presence<'a>) -> Self {
        self.presence = Some(presence);
        self
    }

    pub(crate) fn availability(&self) -> Option<Presence<'a>> {
        self.presence
    }

    pub fn build(self, theme: &FluentTheme, kit: &Kit) -> El {
        let fallback: &'static Icon = if self.group {
            &glyphs::USERS
        } else {
            &glyphs::USER
        };
        let mut avatar = hobel_kit::Avatar::new(self.name)
            .size(self.size)
            .fallback_icon(fallback);
        if let Some(initials) = self.initials {
            avatar = avatar.initials(initials);
        }
        if let Some(photo) = self.image {
            avatar = avatar.image(photo);
        }
        if self.group {
            avatar = avatar.squircle();
        }
        if theme.forced_colors() {
            avatar = avatar.colors(theme.surface(), theme.text());
        }
        let mut image = avatar.build(kit);
        if theme.forced_colors() {
            image = image.outline(1.0, -1.0, theme.text());
        }
        let mut result = col().size(self.size, self.size).child(image.a11y_hidden());
        result = match self.presence {
            Some(presence) => {
                let size = (self.size * 0.36).clamp(10.0, 20.0);
                result
                    .child(
                        el().pin(None, None, Some(-1.0), Some(-1.0))
                            .size(size + 4.0, size + 4.0)
                            .center()
                            .radius(size)
                            .fill(theme.surface())
                            .a11y_hidden()
                            .child(presence.visual(size, theme)),
                    )
                    .description(presence.label())
            }
            None => result,
        };
        if self.name.trim().is_empty() {
            result.a11y_hidden()
        } else {
            result.role("img").label(self.name)
        }
    }
}
