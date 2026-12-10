//! Microsoft's MIT-licensed Fluent System Icons. Names include the designed size, e.g. `calendar_24`.
use hobel::{Color, El, Family, TextStyle, text};

include!(concat!(env!("OUT_DIR"), "/icon_names.rs"));

/// Add both faces to an application's font list to use the catalogs on every platform.
pub const ICON_FONTS: &[&[u8]] = &[
    include_bytes!("../assets/icons/FluentSystemIcons-Regular.ttf"),
    include_bytes!("../assets/icons/FluentSystemIcons-Filled.ttf"),
];

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum IconSet {
    #[default]
    Regular,
    Filled,
}

impl IconSet {
    pub fn entries(self) -> &'static [(&'static str, char)] {
        match self {
            Self::Regular => REGULAR,
            Self::Filled => FILLED,
        }
    }

    pub fn glyph(self, name: &str) -> Option<char> {
        let entries = self.entries();
        entries
            .binary_search_by_key(&name, |(key, _)| key)
            .ok()
            .map(|i| entries[i].1)
    }

    /// Decorative glyph. Give its containing command an accessible name.
    pub fn symbol(self, glyph: char, size: f32, color: Color) -> El {
        let family = match self {
            Self::Regular => "FluentSystemIcons-Regular",
            Self::Filled => "FluentSystemIcons-Filled",
        };
        text(glyph.to_string())
            .font(TextStyle::new(size, 400.0).family(Family::Named(family)))
            .color(color)
            .selection_enabled(false)
            .a11y_hidden()
    }
}
