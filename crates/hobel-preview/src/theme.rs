//! Theme selection and semantic token resolution across `hobel-kit`, `hobel-theme-opencode`,
//! `hobel-fluent`, `hobel-islands`, and custom app-supplied themes.

use std::rc::Rc;

use hobel::Color;
use hobel_fluent::FluentTheme;
use hobel_islands::{IslandsPalette, IslandsTheme};
use hobel_kit::Kit;
use hobel_script::Palette;

/// Active design system used by theme-adaptive widgets and the preview chrome.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum PreviewTheme {
    #[default]
    Kit,
    Opencode,
    Fluent,
    Islands,
    IslandsNavy,
    IslandsSlate,
    Custom(String),
}

impl PreviewTheme {
    /// Parses a CLI / config theme identifier (`kit`, `opencode`, `fluent`, `islands`,
    /// `islands-navy`, `islands-slate`, or any custom name).
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "kit" | "neutral" => Self::Kit,
            "opencode" => Self::Opencode,
            "fluent" | "fluent2" => Self::Fluent,
            "islands" | "jetbrains" | "islands-dark" => Self::Islands,
            "islands-navy" | "deep-navy" => Self::IslandsNavy,
            "islands-slate" | "cool-slate" => Self::IslandsSlate,
            other => Self::Custom(other.to_owned()),
        }
    }

    /// Stable lowercase identifier for serialization, CLI flags, and `@hobel/preview`.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Kit => "kit",
            Self::Opencode => "opencode",
            Self::Fluent => "fluent",
            Self::Islands => "islands",
            Self::IslandsNavy => "islands-navy",
            Self::IslandsSlate => "islands-slate",
            Self::Custom(name) => name.as_str(),
        }
    }

    /// Short human label shown in the preview toolbar.
    pub fn label(&self) -> &str {
        match self {
            Self::Kit => "Kit",
            Self::Opencode => "OpenCode",
            Self::Fluent => "Fluent",
            Self::Islands => "Islands",
            Self::IslandsNavy => "Navy",
            Self::IslandsSlate => "Slate",
            Self::Custom(name) => name.as_str(),
        }
    }

    /// Built-in themes shown in the preview switcher.
    pub fn builtins() -> &'static [Self] {
        &[
            Self::Kit,
            Self::Opencode,
            Self::Fluent,
            Self::Islands,
            Self::IslandsNavy,
            Self::IslandsSlate,
        ]
    }
}

/// Custom app theme registered via [`crate::PreviewApp::with_theme`].
#[derive(Clone)]
pub struct CustomTheme {
    pub name: String,
    pub kit: Rc<dyn Fn(bool) -> Kit>,
    pub palette: Option<Palette>,
}

/// Resolved design-system tokens for the current frame and appearance.
#[derive(Clone)]
pub struct ResolvedTheme {
    pub kind: PreviewTheme,
    pub dark: bool,
    pub kit: Kit,
    pub fluent: FluentTheme,
    pub islands: IslandsTheme,
    pub canvas: Color,
    pub surface: Color,
    pub card: Color,
    pub border: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub danger: Color,
    pub warning: Color,
    pub success: Color,
}

impl ResolvedTheme {
    /// Resolves `theme` for `dark` appearance, checking `customs` for [`PreviewTheme::Custom`].
    pub fn resolve(theme: &PreviewTheme, dark: bool, customs: &[CustomTheme]) -> Self {
        let fluent = FluentTheme::standard(dark, false);
        let islands_palette = match theme {
            PreviewTheme::IslandsNavy => IslandsPalette::DeepNavy,
            PreviewTheme::IslandsSlate => IslandsPalette::CoolSlate,
            _ => IslandsPalette::JetBrainsDark,
        };
        let islands = IslandsTheme::new(islands_palette);

        let kit = match theme {
            PreviewTheme::Kit => Kit::neutral(dark),
            PreviewTheme::Opencode => hobel_theme_opencode::kit(dark).clone(),
            PreviewTheme::Fluent => fluent.kit(dark),
            PreviewTheme::Islands | PreviewTheme::IslandsNavy | PreviewTheme::IslandsSlate => {
                islands.kit()
            }
            PreviewTheme::Custom(name) => customs
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(name))
                .map_or_else(|| Kit::neutral(dark), |c| (c.kit)(dark)),
        };

        let (canvas, surface, card, border, text, text_secondary, accent, on_accent) = match theme {
            PreviewTheme::Fluent => (
                fluent.canvas(),
                fluent.surface(),
                fluent.surface(),
                kit.c.border_base,
                fluent.text(),
                fluent.secondary_text(),
                fluent.accent(),
                Color::WHITE,
            ),
            PreviewTheme::Islands | PreviewTheme::IslandsNavy | PreviewTheme::IslandsSlate => {
                let t = islands.tokens();
                (
                    t.frame,
                    t.island,
                    t.layer_1,
                    t.border,
                    t.text_primary,
                    t.text_secondary,
                    t.accent,
                    t.on_button,
                )
            }
            _ => (
                kit.c.bg_base,
                kit.c.layer_01,
                kit.c.layer_02,
                kit.c.border_base,
                kit.c.text_base,
                kit.c.text_muted,
                kit.c.bg_accent,
                kit.c.text_contrast,
            ),
        };

        Self {
            kind: theme.clone(),
            dark,
            danger: kit.c.danger.fg,
            warning: kit.c.warning.fg,
            success: kit.c.success.fg,
            kit,
            fluent,
            islands,
            canvas,
            surface,
            card,
            border,
            text,
            text_secondary,
            accent,
            on_accent,
        }
    }

    /// This theme with the Kit type ramp scaled by `factor` (a viewport's text size).
    #[must_use]
    pub fn text_scaled(mut self, factor: f32) -> Self {
        if (factor - 1.0).abs() > f32::EPSILON && factor > 0.0 {
            let ty = &mut self.kit.ty;
            for style in [
                &mut ty.ui,
                &mut ty.ui_medium,
                &mut ty.ui_compact,
                &mut ty.small,
                &mut ty.small_medium,
                &mut ty.body,
                &mut ty.body_medium,
                &mut ty.text_small,
                &mut ty.text_small_medium,
                &mut ty.text_xsmall,
                &mut ty.text_xsmall_medium,
                &mut ty.mono,
            ] {
                style.size *= factor;
                style.line_height *= factor;
            }
        }
        self
    }

    /// Semantic colour lookup for `@hobel/ui` colour token props (`fill: "card"`, `color: "accent"`, etc.).
    pub fn lookup(&self, name: &str) -> Option<Color> {
        let c = &self.kit.c;
        Some(match name {
            "bg" | "canvas" => self.canvas,
            "surface" | "layer-1" => self.surface,
            "card" | "layer-2" => self.card,
            "card-border" | "border" => self.border,
            "border-strong" => c.border_strong,
            "text" | "fg" => self.text,
            "text-secondary" | "muted" => self.text_secondary,
            "text-faint" => c.text_faint,
            "separator" => c.border_base,
            "hover" => c.hover,
            "press" => c.pressed,
            "accent" => self.accent,
            "on-accent" => self.on_accent,
            "danger" | "error" => self.danger,
            "warning" | "warn" => self.warning,
            "success" | "ok" => self.success,
            "info" => c.info.fg,
            "accent-soft" => self.accent.alpha(0.14),
            "badge-bg" => self.accent.alpha(0.16),
            "code-bg" => c.surface_base,
            _ => return None,
        })
    }
}

/// Builds a dynamic `hobel-script` [`Palette`] backed by the shared active theme cell.
pub fn palette_for(
    active: Rc<std::cell::RefCell<PreviewTheme>>,
    customs: Rc<Vec<CustomTheme>>,
) -> Palette {
    Rc::new(move |name, dark| {
        let current = active.borrow().clone();
        if let PreviewTheme::Custom(ref custom_name) = current
            && let Some(custom) = customs
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(custom_name))
            && let Some(ref pal) = custom.palette
            && let Some(color) = pal(name, dark)
        {
            return Some(color);
        }
        ResolvedTheme::resolve(&current, dark, &customs).lookup(name)
    })
}
