use hobel::{Color, Cursor, Cx, HelpLook, SystemContrast};
use std::{
    hash::{Hash, Hasher},
    sync::LazyLock,
};

/// Dark workspace color family.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IslandsPalette {
    /// Charcoal frame and darker working panes.
    #[default]
    JetBrainsDark,
    /// Blue-black frame.
    DeepNavy,
    /// Cool gray frame.
    CoolSlate,
}

/// Desktop spacing for repeated controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IslandsDensity {
    /// Full-height rows and tabs.
    #[default]
    Comfortable,
    /// Condensed rows and tabs.
    Compact,
}

/// Ground behind the sidebar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SidebarSurface {
    /// A separate working pane.
    #[default]
    Island,
    /// Flush with the frame.
    OnFrame,
}

// SystemContrast contains floats; compare and hash the same lossless channel bits.
#[derive(Clone, Copy, Debug)]
struct Contrast(SystemContrast);

impl Contrast {
    fn bits(&self) -> [[u32; 4]; 8] {
        let SystemContrast {
            window,
            text,
            highlight,
            highlight_text,
            disabled,
            button,
            button_text,
            link,
        } = self.0;
        [
            window,
            text,
            highlight,
            highlight_text,
            disabled,
            button,
            button_text,
            link,
        ]
        .map(|c| [c.r.to_bits(), c.g.to_bits(), c.b.to_bits(), c.a.to_bits()])
    }
}
impl PartialEq for Contrast {
    fn eq(&self, other: &Self) -> bool {
        self.bits() == other.bits()
    }
}
impl Eq for Contrast {}
impl Hash for Contrast {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bits().hash(state);
    }
}

/// Window or subtree settings, suitable as a memo key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IslandsTheme {
    /// Preferred palette when not in forced colors.
    pub palette: IslandsPalette,
    /// Desktop spacing.
    pub density: IslandsDensity,
    /// Ground for sidebar content.
    pub sidebar_surface: SidebarSurface,
    /// Whether tool stripes display text.
    pub stripe_labels: bool,
    forced_colors: Option<Contrast>,
    reduced_motion: bool,
    touch: bool,
    text_scale_q: u16,
}

impl Default for IslandsTheme {
    fn default() -> Self {
        Self::new(IslandsPalette::default())
    }
}

/// Semantic colors resolved for the current system preferences.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IslandsTokens {
    /// Window ground.
    pub frame: Color,
    /// Floating workspace.
    pub island: Color,
    /// Popup and dock surface.
    pub layer_1: Color,
    /// Raised neutral surface.
    pub layer_2: Color,
    /// Selected row or tab.
    pub selection: Color,
    /// Decorative accent or system link.
    pub accent: Color,
    /// Filled action.
    pub button_fill: Color,
    /// Main text.
    pub text_primary: Color,
    /// Supporting text.
    pub text_secondary: Color,
    /// Quiet text on the three lowest surfaces.
    pub text_muted: Color,
    /// Decorative divider.
    pub border: Color,
    /// Control outline on the three lowest surfaces.
    pub border_active: Color,
    /// Raised control outline.
    pub border_strong: Color,
    /// Focus ring on the window.
    pub border_focus: Color,
    /// Positive status.
    pub ok: Color,
    /// Warning status.
    pub warn: Color,
    /// Destructive or error status.
    pub danger: Color,
    /// Informational status.
    pub info: Color,
    /// Ink and outline for filled buttons.
    pub on_button: Color,
    /// Ink inside selection.
    pub selection_ink: Color,
    /// Disabled text.
    pub disabled: Color,
    /// Identity accents; use labels too, as forced colors unifies them.
    pub agent_palette: [Color; 6],
}

/// Base geometry in points at normal text scale, except for unitless ratios.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IslandsMetrics {
    /// Toolbar excluding chrome.
    pub toolbar_height: f32,
    /// Tool stripe width.
    pub stripe_width: f32,
    /// Square tool tile.
    pub tile_size: f32,
    /// Tool glyph.
    pub icon_size: f32,
    /// Island header.
    pub island_header_height: f32,
    /// Editor and step tabs.
    pub tab_height: f32,
    /// List row.
    pub row_height: f32,
    /// Status bar.
    pub status_bar_height: f32,
    /// Frame gutter.
    pub gap: f32,
    /// Island corner.
    pub island_radius: f32,
    /// Row corner.
    pub row_radius: f32,
    /// Button and field corner.
    pub button_radius: f32,
    /// Tool tile corner.
    pub tile_radius: f32,
    /// Menu corner.
    pub popup_radius: f32,
    /// Maximum fraction of host pane height.
    pub desktop_dock_ratio: f32,
    /// Phone app bar.
    pub app_bar_height: f32,
    /// Exposed scrim beside the drawer.
    pub drawer_edge_gap: f32,
    /// Tool dock excluding safe area.
    pub tool_dock_height: f32,
    /// Minimum touch target.
    pub touch_min: f32,
    /// Bottom sheet corner.
    pub sheet_radius: f32,
    /// Maximum fraction of viewport height.
    pub mobile_dock_ratio: f32,
}

impl IslandsTheme {
    /// Starts a comfortable icon-only theme before resolving system settings.
    pub const fn new(palette: IslandsPalette) -> Self {
        Self {
            palette,
            density: IslandsDensity::Comfortable,
            sidebar_surface: SidebarSurface::Island,
            stripe_labels: false,
            forced_colors: None,
            reduced_motion: false,
            touch: false,
            text_scale_q: 100,
        }
    }

    /// Sets desktop spacing.
    pub const fn density(mut self, density: IslandsDensity) -> Self {
        self.density = density;
        self
    }
    /// Sets the sidebar ground.
    pub const fn sidebar_surface(mut self, surface: SidebarSurface) -> Self {
        self.sidebar_surface = surface;
        self
    }
    /// Chooses wide labelled stripes or narrow icon stripes.
    pub const fn stripe_labels(mut self, enabled: bool) -> Self {
        self.stripe_labels = enabled;
        self
    }

    /// Resolves the default palette for the current window.
    pub fn from_context<S>(cx: &Cx<S>) -> Self {
        Self::default().with_context(cx)
    }

    /// Refreshes system preferences without losing the user's layout choices.
    pub fn with_context<S>(mut self, cx: &Cx<S>) -> Self {
        self.forced_colors = cx.system_contrast().map(Contrast);
        self.reduced_motion = cx.is_reduced_motion();
        self.touch = cx.touch_controls();
        self.text_scale_q = (cx.system_text_scale().max(1.0) * 100.0).round() as u16;
        self
    }

    /// Call at the window root on each view pass. Paint the root with
    /// `tokens().frame` and use `kit().scroll_bar(viewport)` for styled scrollbars.
    pub fn for_window<S>(self, cx: &mut Cx<S>) -> Self {
        let theme = self.with_context(cx);
        let t = theme.tokens();
        cx.foreground(t.text_primary);
        cx.focus_ring(2.0, 2.0, t.border_focus);
        cx.press_cursor(Cursor::Pointer);
        cx.focus_into_popovers();
        let mut look = HelpLook::system(t.frame.luminance() < 0.5)
            .fill(t.layer_1)
            .ink(t.text_primary)
            .ring(1.0, t.border_active)
            .radius(theme.metrics().popup_radius)
            .padding(8.0, 5.0)
            .on_focus(true);
        if theme.immediate_presence() {
            look = look.fade(0.0, 0.0, 1.0);
        }
        if theme.is_forced_colors() {
            look = look.shadows([]);
        }
        cx.help_look(look);
        theme
    }

    /// Whether the system supplies all colors.
    pub const fn is_forced_colors(&self) -> bool {
        self.forced_colors.is_some()
    }
    /// System motion preference, independent of forced colors.
    pub const fn is_reduced_motion(&self) -> bool {
        self.reduced_motion
    }
    /// Whether to reserve touch targets.
    pub const fn touch_controls(&self) -> bool {
        self.touch
    }
    /// Layout multiplier for scaled text, quantized to hundredths.
    pub fn text_scale(&self) -> f32 {
        f32::from(self.text_scale_q) / 100.0
    }

    /// Resolves desktop and mobile budgets for this density and stripe mode.
    pub const fn metrics(&self) -> IslandsMetrics {
        let compact = matches!(self.density, IslandsDensity::Compact);
        IslandsMetrics {
            toolbar_height: 44.0,
            stripe_width: if self.stripe_labels { 80.0 } else { 48.0 },
            tile_size: 40.0,
            icon_size: 20.0,
            island_header_height: 40.0,
            tab_height: if compact { 28.0 } else { 32.0 },
            row_height: if compact { 24.0 } else { 32.0 },
            status_bar_height: 24.0,
            gap: 8.0,
            island_radius: 10.0,
            row_radius: 4.0,
            button_radius: 4.0,
            tile_radius: 6.0,
            popup_radius: 8.0,
            desktop_dock_ratio: 0.55,
            app_bar_height: 52.0,
            drawer_edge_gap: 20.0,
            tool_dock_height: 56.0,
            touch_min: if cfg!(target_os = "android") {
                48.0
            } else {
                44.0
            },
            sheet_radius: 14.0,
            mobile_dock_ratio: 0.7,
        }
    }

    /// Resolves all colors together so no custom color leaks into forced colors.
    pub fn tokens(&self) -> IslandsTokens {
        if let Some(Contrast(c)) = self.forced_colors {
            return IslandsTokens {
                frame: c.window,
                island: c.window,
                layer_1: c.window,
                layer_2: c.window,
                selection: c.highlight,
                accent: c.link,
                button_fill: c.button,
                text_primary: c.text,
                text_secondary: c.text,
                text_muted: c.text,
                border: c.window,
                border_active: c.text,
                border_strong: c.text,
                border_focus: c.text,
                ok: c.text,
                warn: c.text,
                danger: c.text,
                info: c.text,
                on_button: c.button_text,
                selection_ink: c.highlight_text,
                disabled: c.disabled,
                agent_palette: [c.text; 6],
            };
        }
        static PALETTES: LazyLock<[IslandsTokens; 3]> = LazyLock::new(|| {
            let color = |rgb: u32| {
                let decode =
                    |shift: u32| hobel::color::srgb_decode(((rgb >> shift) & 255) as f32 / 255.0);
                Color {
                    r: decode(16),
                    g: decode(8),
                    b: decode(0),
                    a: 1.0,
                }
            };
            let agent_palette =
                [0x94c6ff, 0xe3acff, 0x88dec7, 0xffbf84, 0xffaacc, 0xd0df80].map(color);
            [
                IslandsTokens {
                    frame: color(0x26282b),
                    island: color(0x191a1c),
                    layer_1: color(0x2b2d30),
                    layer_2: color(0x393b40),
                    selection: color(0x2e436e),
                    accent: color(0x3574f0),
                    button_fill: color(0x3369d6),
                    text_primary: color(0xdfe1e5),
                    text_secondary: color(0xbcbec4),
                    text_muted: color(0x9296a0),
                    border: color(0x393b40),
                    border_active: color(0x72767d),
                    border_strong: color(0x9ba5b5),
                    border_focus: color(0xb6cfff),
                    ok: color(0x85d996),
                    warn: color(0xf3c575),
                    danger: color(0xff9e9e),
                    info: color(0x9fc4ff),
                    on_button: Color::WHITE,
                    selection_ink: color(0xdfe1e5),
                    disabled: color(0x9296a0),
                    agent_palette,
                },
                IslandsTokens {
                    frame: color(0x0f141e),
                    island: color(0x161d2b),
                    layer_1: color(0x1d2638),
                    layer_2: color(0x29354a),
                    selection: color(0x1f3b6e),
                    accent: color(0x3b82f6),
                    button_fill: color(0x2c62c4),
                    text_primary: color(0xe3ebfb),
                    text_secondary: color(0xb6c5df),
                    text_muted: color(0x95a8c6),
                    border: color(0x29354a),
                    border_active: color(0x7589a7),
                    border_strong: color(0x93a9ca),
                    border_focus: color(0xa6c8ff),
                    ok: color(0x77d7a7),
                    warn: color(0xf3c575),
                    danger: color(0xffa3ae),
                    info: color(0x9dc5ff),
                    on_button: Color::WHITE,
                    selection_ink: color(0xe3ebfb),
                    disabled: color(0x95a8c6),
                    agent_palette,
                },
                IslandsTokens {
                    frame: color(0x161a20),
                    island: color(0x1f252e),
                    layer_1: color(0x272f3b),
                    layer_2: color(0x343e4d),
                    selection: color(0x274472),
                    accent: color(0x3d7ef0),
                    button_fill: color(0x3064c6),
                    text_primary: color(0xe4e9f2),
                    text_secondary: color(0xbdc8d9),
                    text_muted: color(0x9ba8ba),
                    border: color(0x343e4d),
                    border_active: color(0x7a899e),
                    border_strong: color(0x9caec6),
                    border_focus: color(0xa9c7ff),
                    ok: color(0x81d6a2),
                    warn: color(0xf3ca83),
                    danger: color(0xffa3ae),
                    info: color(0x9fc4ff),
                    on_button: Color::WHITE,
                    selection_ink: color(0xe4e9f2),
                    disabled: color(0x9ba8ba),
                    agent_palette,
                },
            ]
        });
        PALETTES[self.palette as usize]
    }
}
