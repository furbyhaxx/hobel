//! Semantic colors and typography shared by Fluent controls.

use hobel::{Color, Cx, SystemContrast, TextStyle};

/// The Fluent palette resolved for the current window's appearance.
#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub struct FluentTheme {
    pub(crate) density: FluentDensity,
    pub(crate) overlay_elevation: FluentElevation,
    pub(crate) reduced_motion: bool,
    text_scale_percent: u16,
    pub(crate) forced_colors: bool,
    pub(crate) canvas: Color,
    pub(crate) surface: Color,
    pub(crate) selected: Color,
    pub(crate) text: Color,
    pub(crate) button_fill: Color,
    pub(crate) button_text: Color,
    pub(crate) button_active_text: Color,
    pub(crate) secondary_text: Color,
    pub(crate) stroke: Color,
    pub(crate) field_fill: Color,
    pub(crate) field_stroke: Color,
    field_hint: Color,
    pub(crate) hover: Color,
    pub(crate) pressed: Color,
    pub(crate) accent: Color,
    pub(crate) accent_hover: Color,
    pub(crate) accent_pressed: Color,
    pub(crate) on_accent: Color,
    pub(crate) on_active_accent: Color,
    pub(crate) caption_hover: Color,
    pub(crate) focus: Color,
    pub(crate) disabled_fill: Color,
    pub(crate) disabled_text: Color,
}

/// Density of Fluent controls and their supporting content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FluentDensity {
    #[default]
    Standard,
    Compact,
}

/// Shadow treatment for elevated Fluent surfaces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FluentElevation {
    #[default]
    Standard,
    Flat,
}

impl FluentTheme {
    pub const BODY: TextStyle = TextStyle::new(14.0, 400.0).lh(20.0);
    pub const CAPTION: TextStyle = TextStyle::new(12.0, 400.0).lh(16.0);
    pub const SUBTITLE: TextStyle = TextStyle::new(20.0, 600.0).lh(28.0);
    pub const TITLE: TextStyle = TextStyle::new(28.0, 600.0).lh(36.0);
    pub(crate) const BUTTON: TextStyle = Self::BODY;

    pub fn body_style(self) -> TextStyle {
        match self.density {
            FluentDensity::Standard => Self::BODY,
            FluentDensity::Compact => Self::CAPTION,
        }
    }

    pub fn control_height(self) -> f32 {
        match self.density {
            FluentDensity::Standard => 32.0,
            FluentDensity::Compact => 28.0,
        }
    }

    pub fn surface_padding(self) -> f32 {
        match self.density {
            FluentDensity::Standard => 12.0,
            FluentDensity::Compact => 8.0,
        }
    }

    /// Expand fixed-height text surfaces along with the window's text scale.
    pub fn scaled_height(self, height: f32) -> f32 {
        height * f32::from(self.text_scale_percent) / 100.0
    }

    /// Scale a base text style once for the window's system text size.
    pub fn scaled_text(self, style: TextStyle) -> TextStyle {
        TextStyle {
            size: self.scaled_height(style.size),
            line_height: self.scaled_height(style.line_height),
            tracking: self.scaled_height(style.tracking),
            ..style
        }
    }

    /// Resolves the current light, dark, or system contrast palette. Pass the resolved
    /// theme as part of the version of any memo that captures it.
    pub fn from_context<S>(cx: &Cx<S>) -> Self {
        let mut theme = match cx.system_contrast() {
            Some(colors) => Self::system_contrast(colors),
            None => {
                let accent = cx.accent();
                let ink = if accent.luminance() > 0.179 {
                    Color::BLACK
                } else {
                    Color::WHITE
                };
                let mut theme = Self::standard(cx.system_dark(), cx.system_increased_contrast())
                    .with_accent(accent, ink);
                theme.caption_hover =
                    Self::caption_fill(cx.accent_for_appearance(false).mix(accent, 0.13));
                theme
            }
        };
        theme.reduced_motion = cx.is_reduced_motion();
        theme.text_scale_percent = (cx.system_text_scale().max(1.0) * 100.0).round() as u16;
        theme
    }

    /// Resolve the window theme, style help tooltips and use a pointing hand for enabled press
    /// targets. Hobel keeps explicit and text editing cursors on their respective targets.
    pub fn for_window<S>(cx: &mut Cx<S>) -> Self {
        cx.press_cursor(hobel::Cursor::Pointer);
        let theme = Self::from_context(cx);
        cx.help_look(crate::tooltip::look(theme));
        cx.focus_into_popovers();
        theme
    }

    /// Use neutral window glyphs and accent highlights for minimize and maximize/restore.
    pub fn apply_caption<S>(&self, cx: &mut Cx<S>, active: bool) {
        cx.caption_color(if active {
            self.text
        } else {
            self.secondary_text
        });
        cx.caption_highlight(
            self.caption_hover,
            self.caption_hover.mix(Color::BLACK, 0.18),
            Color::WHITE,
        );
    }

    fn caption_fill(accent: Color) -> Color {
        // A white glyph stays legible over bright system or brand accents.
        let strength = 0.17 / accent.luminance().max(0.17);
        Color::BLACK.mix(accent, strength)
    }

    /// The main window's solid background.
    pub fn canvas(self) -> Color {
        self.canvas
    }

    /// Whether the platform supplied a user-selected system contrast palette.
    pub fn forced_colors(self) -> bool {
        self.forced_colors
    }

    /// The background for content surfaces above the canvas.
    pub fn surface(self) -> Color {
        self.surface
    }

    /// Background of the current location or highlighted suggestion.
    pub fn selected(self) -> Color {
        self.selected
    }

    /// Foreground paired with the selected background, including in system contrast themes.
    pub fn selected_text(self) -> Color {
        if self.forced_colors {
            self.button_active_text
        } else {
            self.text
        }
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

    /// Apply a brand accent and its paired ink while respecting the user's contrast palette.
    pub fn with_accent(mut self, accent: Color, ink: Color) -> Self {
        if !self.forced_colors {
            self.accent = accent;
            self.accent_hover = accent.mix(ink, 0.15);
            self.accent_pressed = accent.mix(ink, 0.25);
            self.selected = self.selected.mix(accent, 0.012);
            self.hover = self.hover.mix(accent, 0.016);
            self.pressed = self.pressed.mix(accent, 0.022);
            self.on_accent = ink;
            self.on_active_accent = ink;
            self.caption_hover = Self::caption_fill(accent);
        }
        self
    }

    /// Placeholder text and the trailing filter glyph on a text-field surface.
    pub fn field_hint(self) -> Color {
        self.field_hint
    }

    /// Active and inactive selection brushes and their paired text colors.
    pub fn text_selection(self) -> hobel::SelectionStyle {
        hobel::SelectionStyle::new(self.accent)
            .ink(self.on_accent)
            .inactive(self.selected, Some(self.selected_text()))
    }

    pub fn control(self) -> Color {
        self.button_fill
    }
    pub fn disabled_text(self) -> Color {
        self.disabled_text
    }
    pub fn hover(self) -> Color {
        self.hover
    }
    pub fn focus(self) -> Color {
        self.focus
    }

    /// The user-selected colors from a forced-colors or contrast theme.
    pub fn system_contrast(colors: SystemContrast) -> Self {
        Self {
            density: FluentDensity::Standard,
            overlay_elevation: FluentElevation::Standard,
            reduced_motion: false,
            text_scale_percent: 100,
            forced_colors: true,
            canvas: colors.window,
            surface: colors.window,
            selected: colors.highlight,
            text: colors.text,
            button_fill: colors.button,
            button_text: colors.button_text,
            button_active_text: colors.highlight_text,
            secondary_text: colors.text,
            stroke: colors.button_text,
            field_fill: colors.window,
            field_stroke: colors.button_text,
            field_hint: colors.text,
            hover: colors.highlight,
            pressed: colors.highlight,
            accent: colors.highlight,
            accent_hover: colors.button,
            accent_pressed: colors.button,
            on_accent: colors.highlight_text,
            on_active_accent: colors.button_text,
            caption_hover: colors.highlight,
            focus: colors.text,
            disabled_fill: colors.button,
            disabled_text: colors.disabled,
        }
    }

    /// A light or dark palette. Increased contrast strengthens neutral boundaries.
    pub fn standard(dark: bool, increased_contrast: bool) -> Self {
        let color = |value: u32| {
            let channel =
                |shift: u32| hobel::color::srgb_decode(((value >> shift) & 0xff) as f32 / 255.0);
            Color {
                r: channel(16),
                g: channel(8),
                b: channel(0),
                a: 1.0,
            }
        };
        let pick = |light, dark_value| color(if dark { dark_value } else { light });
        let text = pick(0x191919, 0xfafafa);
        let surface = pick(0xfdfdfd, 0x2b2b2b);
        let on_accent = pick(0xffffff, 0x102535);
        Self {
            density: FluentDensity::Standard,
            overlay_elevation: FluentElevation::Standard,
            reduced_motion: false,
            text_scale_percent: 100,
            forced_colors: false,
            canvas: pick(0xf3f3f3, 0x202020),
            surface,
            selected: pick(0xe6e6e6, 0x303030),
            text,
            button_fill: pick(0xffffff, 0x383838),
            button_text: text,
            button_active_text: text,
            secondary_text: if increased_contrast {
                text
            } else {
                pick(0x515151, 0xc6c6c6)
            },
            stroke: if increased_contrast {
                text
            } else {
                pick(0x8a8a8a, 0x777777)
            },
            field_fill: pick(0xffffff, 0x1f1f1f),
            field_hint: if increased_contrast {
                text
            } else {
                pick(0x646464, 0x969696)
            },
            field_stroke: if increased_contrast {
                text
            } else {
                pick(0xcfcfcf, 0x303030)
            },
            hover: pick(0xececec, 0x454545),
            pressed: pick(0xededed, 0x292929),
            accent: pick(0x0f6cbd, 0x61c5fa),
            accent_hover: pick(0x115ea3, 0x7acffb),
            accent_pressed: pick(0x0c3b66, 0x4aa5d9),
            on_accent,
            on_active_accent: on_accent,
            caption_hover: pick(0x0f6cbd, 0x0f6cb5),
            focus: text,
            disabled_fill: pick(0xe0e0e0, 0x333333),
            disabled_text: pick(0x707070, 0x9e9e9e),
        }
    }
}
