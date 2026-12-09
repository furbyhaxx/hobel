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
    pub const CAPTION: TextStyle = TextStyle::new(12.0, 400.0).lh(16.0);
    pub const SUBTITLE: TextStyle = TextStyle::new(20.0, 600.0).lh(28.0);
    pub const TITLE: TextStyle = TextStyle::new(28.0, 600.0).lh(36.0);
    pub(crate) const BUTTON: TextStyle = TextStyle::new(14.0, 600.0).lh(20.0);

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

    /// Accent foreground for selected indicators on the canvas.
    pub fn accent(self) -> Color {
        self.accent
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
        let color = |value: u32| {
            let channel =
                |shift: u32| rune::color::srgb_decode(((value >> shift) & 0xff) as f32 / 255.0);
            Color {
                r: channel(16),
                g: channel(8),
                b: channel(0),
                a: 1.0,
            }
        };
        let pick = |light, dark_value| color(if dark { dark_value } else { light });
        let text = pick(0x242424, 0xffffff);
        let surface = pick(0xffffff, 0x292929);
        let on_accent = pick(0xffffff, 0x102535);
        Self {
            forced_colors: false,
            canvas: pick(0xf5f5f5, 0x202020),
            surface,
            text,
            button_fill: surface,
            button_text: text,
            button_active_text: text,
            secondary_text: if increased_contrast {
                text
            } else {
                pick(0x616161, 0xd6d6d6)
            },
            stroke: if increased_contrast {
                text
            } else {
                pick(0x8a8a8a, 0x777777)
            },
            hover: pick(0xebebeb, 0x383838),
            pressed: pick(0xd6d6d6, 0x474747),
            accent: pick(0x0f6cbd, 0x61c5fa),
            accent_hover: pick(0x115ea3, 0x7acffb),
            accent_pressed: pick(0x0c3b66, 0x4aa5d9),
            on_accent,
            on_active_accent: on_accent,
            focus: text,
            disabled_fill: pick(0xe0e0e0, 0x333333),
            disabled_text: pick(0x707070, 0x9e9e9e),
        }
    }
}
