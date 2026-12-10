//! Fluent image, icon, text and link treatments above Hobel's rendering and input.

use hobel::{
    Color, Cursor, El, Link as InlineLink, LinkPaint, Span, SurfaceFit, TextStyle, Tx, el, icon,
    text,
};
use hobel_kit::headless;

use crate::{FluentTheme, icons::IconSet};

/// Named roles from the Fluent typography ramp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextRole {
    Caption,
    #[default]
    Body,
    BodyStrong,
    Subtitle,
    Title,
    LargeTitle,
    Display,
}

impl TextRole {
    pub const fn style(self) -> TextStyle {
        match self {
            Self::Caption => FluentTheme::CAPTION,
            Self::Body => FluentTheme::BODY,
            Self::BodyStrong => TextStyle::new(14.0, 600.0).lh(20.0),
            Self::Subtitle => FluentTheme::SUBTITLE,
            Self::Title => FluentTheme::TITLE,
            Self::LargeTitle => TextStyle::new(40.0, 600.0).lh(52.0),
            Self::Display => TextStyle::new(68.0, 600.0).lh(92.0),
        }
    }
}

pub struct Text {
    value: String,
    role: TextRole,
    heading: Option<u32>,
    secondary: bool,
}

impl Text {
    pub fn new(value: impl Into<String>, role: TextRole) -> Self {
        Self {
            value: value.into(),
            role,
            heading: None,
            secondary: false,
        }
    }

    pub fn heading(mut self, level: u32) -> Self {
        self.heading = Some(level);
        self
    }

    pub fn secondary(mut self, secondary: bool) -> Self {
        self.secondary = secondary;
        self
    }

    pub fn build(self, theme: &FluentTheme) -> El {
        let ink = if self.secondary {
            theme.secondary_text()
        } else {
            theme.text()
        };
        let visual = text(self.value).font(self.role.style()).color(ink).wrap();
        match self.heading {
            Some(level) => visual.role("heading").level(level),
            None => visual,
        }
    }
}

/// Images use Hobel's content-addressed decoder. The caller supplies the decoded or pending handle.
pub struct Image<'a> {
    source: Option<&'a hobel::Image>,
    alt: Option<String>,
    fit: SurfaceFit,
    height: f32,
    fallback: Option<El>,
}

impl<'a> Image<'a> {
    pub fn new(source: Option<&'a hobel::Image>, height: f32) -> Self {
        Self {
            source,
            alt: None,
            fit: SurfaceFit::Fill,
            height: height.max(0.0),
            fallback: None,
        }
    }

    /// Describe meaningful imagery. A blank description makes the image decorative.
    pub fn alt(mut self, alternative: impl Into<String>) -> Self {
        let alternative = alternative.into();
        self.alt = (!alternative.trim().is_empty()).then_some(alternative);
        self
    }

    /// `Fit` preserves the whole image. `Fill` covers the frame and crops the excess.
    pub fn fit(mut self, fit: SurfaceFit) -> Self {
        self.fit = fit;
        self
    }

    /// Visible content painted under the image until pixels are ready, or if loading fails.
    pub fn fallback(mut self, fallback: El) -> Self {
        self.fallback = Some(fallback);
        self
    }

    pub fn build(self, theme: &FluentTheme) -> El {
        let fallback = self
            .fallback
            .unwrap_or_else(|| icon(&hobel_icons::IMAGE, 24.0).color(theme.secondary_text()));
        let mut frame = el()
            .w_full()
            .h(self.height)
            .center()
            .radius(6.0)
            .clip_rounded(6.0)
            .fill(theme.control())
            .child(fallback.a11y_hidden());
        if let Some(source) = self.source {
            frame = frame.child(
                el().absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .pixels_fit(source.pixels(), self.fit)
                    .a11y_hidden(),
            );
        }
        match self.alt {
            Some(alt) => frame.role("img").label(alt),
            None => frame.a11y_hidden(),
        }
    }
}

enum Glyph {
    Path(&'static hobel::Icon),
    Font(IconSet, char),
}

/// A Fluent icon, either a Hobel vector asset or a named Microsoft system icon.
pub struct Icon {
    glyph: Glyph,
    size: f32,
    label: Option<String>,
}

impl Icon {
    pub fn new(icon: &'static hobel::Icon, size: f32) -> Self {
        Self {
            glyph: Glyph::Path(icon),
            size,
            label: None,
        }
    }

    pub fn from_set(set: IconSet, name: &str, size: f32) -> Option<Self> {
        Some(Self {
            glyph: Glyph::Font(set, set.glyph(name)?),
            size,
            label: None,
        })
    }

    /// A meaningful standalone symbol. Unnamed icons are decorative.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn build(self, theme: &FluentTheme) -> El {
        let visual = self.visual(theme.text());
        match self.label {
            Some(label) => el()
                .size(self.size, self.size)
                .center()
                .role("img")
                .label(label)
                .child(visual.a11y_hidden()),
            None => visual.a11y_hidden(),
        }
    }

    /// An icon-only command with an explicit accessible name and keyboard activation.
    pub fn button<S: 'static>(
        self,
        key: impl Into<String>,
        label: impl Into<String>,
        theme: &FluentTheme,
        action: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let visual = self
            .visual(theme.text())
            .group_color(theme.button_active_text)
            .a11y_hidden();
        headless::Button::new(
            el().key(key.into())
                .size(self.size.max(18.0) + 14.0, self.size.max(18.0) + 14.0)
                .center()
                .radius(4.0)
                .cursor(Cursor::Pointer)
                .hover_group_pointer()
                .hover_fill(theme.hover())
                .press_fill(theme.pressed)
                .focus_ring(2.0, 0.0, theme.focus())
                .child(visual),
        )
        .label(label)
        .on_press_tx(action)
        .build()
    }

    fn visual(&self, ink: Color) -> El {
        match self.glyph {
            Glyph::Path(glyph) => icon(glyph, self.size).color(ink),
            Glyph::Font(set, glyph) => set.symbol(glyph, self.size, ink),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkAppearance {
    #[default]
    Accent,
    Subtle,
    OnAccent,
}

/// A link that keeps Hobel's hit and focus geometry across wrapped lines.
pub struct Link {
    key: String,
    label: String,
    appearance: LinkAppearance,
    underline: bool,
    target: Option<String>,
}

impl Link {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            appearance: LinkAppearance::Accent,
            underline: true,
            target: None,
        }
    }

    pub fn appearance(mut self, appearance: LinkAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Keep the underline at rest when true. Focus and hover always underline.
    pub fn inline(mut self, underline: bool) -> Self {
        self.underline = underline;
        self
    }

    pub fn build<S: 'static>(
        self,
        theme: &FluentTheme,
        f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        self.visual(theme).on_link(move |s, _, tx| f(s, tx))
    }

    /// Supplies the external address for assistive technology and link context commands.
    pub fn href(mut self, target: impl Into<String>) -> Self {
        self.target = Some(target.into());
        self
    }

    fn visual(self, theme: &FluentTheme) -> El {
        let ink = match self.appearance {
            LinkAppearance::Accent if theme.forced_colors() => theme.text(),
            LinkAppearance::Accent => theme.text().mix(theme.accent(), 0.64),
            LinkAppearance::Subtle => theme.text(),
            LinkAppearance::OnAccent => theme.on_accent,
        };
        let range = 0..self.label.len();
        let base = Span::new(range.start, range.end).color(ink);
        let base = if self.underline {
            base.underline(ink)
        } else {
            base
        };
        let paint = LinkPaint::new().underline(ink);
        let mut link = InlineLink::new(range, self.key);
        if let Some(target) = self.target {
            link = link.href(target);
        }
        text(self.label)
            .font(FluentTheme::BODY)
            .color(ink)
            .wrap()
            .w_full()
            .spans([base])
            .link(link.hover(paint).focused(paint.ring(theme.focus(), 2.0)))
    }
}
