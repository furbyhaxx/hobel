use crate::{IslandsDensity, IslandsPalette, IslandsTheme, SidebarSurface};
use hobel::Cx;
use hobel_kit::Kit;

/// Pass the same scope to a subtree's trigger and its anchored overlay.
/// Changes produce a new value without mutating siblings or the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct IslandsScope(IslandsTheme);

impl IslandsScope {
    /// Starts a scope from a resolved window theme.
    pub const fn new(theme: IslandsTheme) -> Self {
        Self(theme)
    }

    /// Starts a scope with the current system preferences.
    pub fn from_context<S>(cx: &Cx<S>) -> Self {
        Self(IslandsTheme::from_context(cx))
    }

    /// Changes the palette underneath any system contrast override.
    pub const fn palette(mut self, palette: IslandsPalette) -> Self {
        self.0.palette = palette;
        self
    }

    /// Changes row and tab density.
    pub const fn density(self, density: IslandsDensity) -> Self {
        Self(self.0.density(density))
    }

    /// Chooses the ground behind the sidebar.
    pub const fn sidebar_surface(self, surface: SidebarSurface) -> Self {
        Self(self.0.sidebar_surface(surface))
    }

    /// Reserves width for visible tool labels.
    pub const fn stripe_labels(self, enabled: bool) -> Self {
        Self(self.0.stripe_labels(enabled))
    }

    /// Shares all resolved settings with a child view.
    pub const fn theme(&self) -> &IslandsTheme {
        &self.0
    }

    /// Builds the same Kit skin for controls and overlays.
    pub fn kit(&self) -> Kit {
        self.0.kit()
    }
}

#[cfg(test)]
#[path = "theme_scope_tests.rs"]
mod tests;
