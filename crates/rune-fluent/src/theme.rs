//! Semantic colors and typography shared by Fluent controls.

use rune::{Color, Cx, SystemContrast, TextStyle};

/// The Fluent palette resolved for the current window's appearance.
#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub struct FluentTheme {
    pub(crate) forced_colors: bool,
    pub(crate) canvas: Color,
    pub(crate) surface: Color,
    pub(crate) text: Color,
    pub(crate) button_fill: Color,
    pub(crate) button_text: Color,
    pub(crate) button_active_text: Color,
    pub(crate) secondary_text: Color,
    pub(crate) stroke: Color,
    pub(crate) hover: Color,
    pub(crate) pressed: Color,
    pub(crate) accent: Color,
    pub(crate) accent_hover: Color,
    pub(crate) accent_pressed: Color,
    pub(crate) on_accent: Color,
    pub(crate) on_active_accent: Color,
    pub(crate) focus: Color,
    pub(crate) disabled_fill: Color,
    pub(crate) disabled_text: Color,
}

impl FluentTheme {
    pub const BODY: TextStyle = TextStyle::new(14.0, 400.0).lh(20.0);
    pub(crate) const BUTTON: TextStyle = TextStyle::new(14.0, 600.0).lh(20.0);
    pub(crate) const CAPTION: TextStyle = TextStyle::new(12.0, 400.0).lh(16.0);

    /// Resolves the current light, dark, or system contrast palette. Pass the resolved
    /// theme as part of the version of any memo that captures it.
    pub fn from_context<S>(cx: &Cx<S>) -> Self {
        match cx.system_contrast() {
            Some(colors) => Self::system_contrast(colors),
            None => Self::standard(cx.system_dark(), cx.system_increased_contrast()),
        }
    }

    /// The main window's solid background.
    pub fn canvas(self) -> Color {
        self.canvas
    }

    /// The background for content surfaces above the canvas.
    pub fn surface(self) -> Color {
        self.surface
    }

    /// Primary foreground on the canvas and content surfaces.
    pub fn text(self) -> Color {
        self.text
    }

    /// Supporting foreground on the canvas and content surfaces.
    pub fn secondary_text(self) -> Color {
        self.secondary_text
    }

    /// The user-selected colors from a forced-colors or contrast theme.
    pub fn system_contrast(colors: SystemContrast) -> Self {
        Self {
            forced_colors: true,
            canvas: colors.window,
            surface: colors.window,
            text: colors.text,
            button_fill: colors.button,
            button_text: colors.button_text,
            button_active_text: colors.highlight_text,
            secondary_text: colors.text,
            stroke: colors.button_text,
            hover: colors.highlight,
            pressed: colors.highlight,
            accent: colors.highlight,
            accent_hover: colors.button,
            accent_pressed: colors.button,
            on_accent: colors.highlight_text,
            on_active_accent: colors.button_text,
            focus: colors.text,
            disabled_fill: colors.button,
            disabled_text: colors.disabled,
        }
    }

    /// A light or dark palette. Increased contrast strengthens neutral boundaries.
    pub fn standard(dark: bool, increased_contrast: bool) -> Self {
        let color = |value| rune::color::hex(value).expect("valid Fluent theme color");
        let pick = |light, dark_value| color(if dark { dark_value } else { light });
        let text = pick("#242424", "#ffffff");
        let surface = pick("#ffffff", "#292929");
        Self {
            forced_colors: false,
            canvas: pick("#f5f5f5", "#202020"),
            surface,
            text,
            button_fill: surface,
            button_text: text,
            button_active_text: text,
            secondary_text: if increased_contrast {
                text
            } else {
                pick("#616161", "#d6d6d6")
            },
            stroke: if increased_contrast {
                text
            } else {
                pick("#8a8a8a", "#777777")
            },
            hover: pick("#ebebeb", "#383838"),
            pressed: pick("#d6d6d6", "#474747"),
            accent: color("#0f6cbd"),
            accent_hover: color("#115ea3"),
            accent_pressed: color("#0c3b66"),
            on_accent: Color::WHITE,
            on_active_accent: Color::WHITE,
            focus: pick("#242424", "#ffffff"),
            disabled_fill: pick("#e0e0e0", "#333333"),
            disabled_text: pick("#707070", "#9e9e9e"),
        }
    }
}
