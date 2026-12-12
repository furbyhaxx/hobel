//! Scoped Fluent palettes and layout tokens.

use hobel::{Color, Cx};
use hobel_kit::Kit;

use crate::{FluentDensity, FluentElevation, FluentTheme};

/// An inherited theme value for one subtree and any overlays it creates.
///
/// Resolve the root from the window, copy it to start a nested scope, and pass
/// the same scope to both the trigger and the mounted overlay. The resolved
/// theme is hashable and can be part of a memo's version.
#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub struct FluentScope {
    theme: FluentTheme,
    dark: bool,
}

#[cfg(test)]
#[path = "theme_scope_tests.rs"]
mod tests;

impl FluentScope {
    pub fn from_context<S>(cx: &Cx<S>) -> Self {
        Self::new(FluentTheme::from_context(cx), cx.system_dark())
    }

    pub const fn new(theme: FluentTheme, dark: bool) -> Self {
        Self { theme, dark }
    }

    /// Override the subtree accent while retaining the root window's caption color.
    pub fn accent(mut self, fill: Color, ink: Color) -> Self {
        let caption = self.theme.caption_hover;
        self.theme = self.theme.with_accent(fill, ink);
        self.theme.caption_hover = caption;
        self
    }

    /// Override the overlay surface and its corresponding foreground.
    pub fn surface(mut self, fill: Color, ink: Color) -> Self {
        if !self.theme.forced_colors() {
            self.theme.surface = fill;
            self.theme.text = ink;
            self.theme.secondary_text = ink;
        }
        self
    }

    pub fn density(mut self, density: FluentDensity) -> Self {
        self.theme.density = density;
        self
    }

    pub fn elevation(mut self, elevation: FluentElevation) -> Self {
        self.theme.overlay_elevation = elevation;
        self
    }

    pub const fn theme(&self) -> &FluentTheme {
        &self.theme
    }

    pub fn kit(&self) -> Kit {
        self.theme.kit(self.dark)
    }
}
