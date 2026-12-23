//! One value that makes an app look like itself: accent, tinted neutrals, corners and density.

use hobel::{el, icon, oklch, Color, Cx, El, Icon, TextStyle};

use super::palette::{contrast, readable, PaletteFocus, PaletteSeed};
use crate::{
    BySize, ButtonMetrics, CheckboxColors, DialogMetrics, FieldMetrics, IconButtonMetrics, Kit, PopupRowMetrics, Radius,
    SegmentedMetrics, TextAreaMetrics, WellColors,
};

/// How round an app's surfaces and controls are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Corners {
    /// Tools and dense data: 4 pt controls, 6 pt cards.
    Sharp,
    /// Most apps: 8 pt controls, 12 pt cards.
    #[default]
    Soft,
    /// Friendly consumer apps: 12 pt controls, 18 pt cards.
    Round,
}

/// An app's look, from which [`Brand::kit`] builds the whole [`Kit`] for light and dark, mouse
/// and touch, and the system's high-contrast themes.
///
/// ```
/// use hobel_kit::{Brand, Corners};
/// const BRAND: Brand = Brand::new(152.0).corners(Corners::Round);
/// let light = BRAND.kit_for(false, false);
/// let phone_dark = BRAND.kit_for(true, true);
/// assert!(phone_dark.dark && !light.dark);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brand {
    hue: f32,
    chroma: f32,
    tint: f32,
    corners: Corners,
    compact: bool,
}

impl Brand {
    /// A brand whose accent sits at `hue` degrees on the OKLCH wheel: 25 red, 50 orange,
    /// 80 amber, 130 lime, 152 green, 185 teal, 230 sky, 262 blue, 285 indigo, 305 violet,
    /// 350 pink.
    pub const fn new(hue: f32) -> Self {
        Self { hue, chroma: 0.165, tint: 1.0, corners: Corners::Soft, compact: false }
    }

    /// Accent saturation, from `0.0` (monochrome) to `0.25`. The default is `0.165`.
    pub const fn chroma(mut self, chroma: f32) -> Self {
        self.chroma = chroma;
        self
    }

    /// How much of the accent's hue the greys carry: `0.0` neutral, `1.0` the default, `3.0` warm
    /// paper or deep navy.
    pub const fn tint(mut self, tint: f32) -> Self {
        self.tint = tint;
        self
    }

    /// Corner rounding.
    pub const fn corners(mut self, corners: Corners) -> Self {
        self.corners = corners;
        self
    }

    /// Smaller desktop controls for dense professional tools. Touch sizes stay the same.
    pub const fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// A square app icon: `mark` in white on the brand's colour, edge to edge so each system can
    /// cut its own shape. Snapshot it to a PNG and name that file as `icon` in `Hobel.toml`.
    pub fn app_icon(&self, mark: &'static Icon, side: f32) -> El {
        let top = oklch(0.66, self.chroma, self.hue);
        let bottom = oklch(0.46, self.chroma, self.hue + 14.0);
        el().size(side, side).center().gradient(top, bottom).child(icon(mark, side * 0.5).color(Color::WHITE))
    }

    /// The kit for this window: its touch metrics, and the user's high-contrast theme when one is
    /// on. Type and controls grow with the text size set in the system, up to twice their own.
    /// Pass the appearance to draw, usually `cx.system_dark()` or the user's override.
    pub fn kit<S>(&self, dark: bool, cx: &Cx<S>) -> Kit {
        if cx.system_contrast().is_some() {
            return Kit::dynamic_for_cx(dark, cx);
        }
        self.build(dark, cx.touch_controls(), cx.system_text_scale())
    }

    /// The kit for an appearance and input kind, without a window.
    pub fn kit_for(&self, dark: bool, touch: bool) -> Kit {
        self.build(dark, touch, 1.0)
    }

    fn build(&self, dark: bool, touch: bool, text_scale: f32) -> Kit {
        let grey = 0.0045 * self.tint;
        let (bg, fg, accent) = if dark {
            (
                oklch(0.165, grey * 1.6, self.hue),
                oklch(0.965, grey * 0.6, self.hue),
                oklch(0.76, self.chroma * 0.86, self.hue),
            )
        } else {
            (oklch(0.977, grey, self.hue), oklch(0.215, grey * 2.2, self.hue), oklch(0.555, self.chroma, self.hue))
        };
        let accent = readable(bg, accent, 4.6);
        let mut k = Kit::from_palette_focus(PaletteSeed { bg, fg, accent }, PaletteFocus::Accent);
        let raised = if dark { oklch(0.212, grey * 1.8, self.hue) } else { Color::WHITE };
        let on_accent = if contrast(accent, Color::WHITE) >= 4.5 { Color::WHITE } else { oklch(0.17, 0.02, self.hue) };
        let c = &mut k.c;
        c.layer_01 = raised;
        c.surface_raised = raised;
        c.surface_raised_base = raised;
        c.bg_button_neutral = if dark { oklch(0.262, grey * 1.8, self.hue) } else { Color::WHITE };
        c.bg_icon_button_contrast = accent;
        c.submit_fg = on_accent;
        c.submit_icon = on_accent;
        c.submit_highlight = Color::WHITE.alpha(0.0);
        for under in [bg, raised] {
            c.text_muted = readable(crate::over(c.pressed, under), c.text_muted, 4.6);
            c.text_muted = readable(crate::over(c.layer_03, under), c.text_muted, 4.6);
        }
        c.submit_hover = if dark { Color::WHITE.alpha(0.14) } else { Color::BLACK.alpha(0.10) };

        let shade = if dark { Color::WHITE } else { fg };
        k.metrics.well = Some(WellColors {
            fill: shade.alpha(if dark { 0.065 } else { 0.04 }),
            edge: shade.alpha(0.08),
            thumb: if dark { oklch(0.36, grey * 1.8, self.hue) } else { Color::WHITE },
        });
        k.metrics.checkbox = Some(CheckboxColors { fill: accent, border: accent, mark: on_accent });

        let step = |xs, sm, md, lg, xl| Radius { xs, sm, md, lg, xl };
        k.radius = match self.corners {
            Corners::Sharp => step(2.0, 3.0, 4.0, 6.0, 8.0),
            Corners::Soft => step(4.0, 6.0, 8.0, 12.0, 16.0),
            Corners::Round => step(6.0, 9.0, 12.0, 18.0, 24.0),
        };
        k.popover_escape = true;
        k.segments_fit_labels = true;
        let taller = self.type_scale(&mut k, touch, text_scale.clamp(0.85, 2.0));
        self.control_sizes(&mut k);
        if touch {
            k = k.with_touch_metrics();
        }
        k.metrics.grow_controls(taller);
        k.metrics.progress_fill = Some(accent);
        k.metrics.dialog = Some(DialogMetrics {
            padding: 20.0,
            radius: k.radius.xl,
            title: Some(k.ty.heading()),
            ..DialogMetrics::kit(&k)
        });
        k
    }

    /// Sets the type and returns how much taller a line of control text is than at scale 1.
    fn type_scale(&self, k: &mut Kit, touch: bool, scale: f32) -> f32 {
        let (body, ui, small) = match (touch, self.compact) {
            (true, _) => (16.0, 15.0, 13.0),
            (false, false) => (14.0, 14.0, 12.0),
            (false, true) => (13.0, 13.0, 12.0),
        };
        let style = |size: f32, weight: f32, leading: f32| {
            let size = size * scale;
            TextStyle::new(size, weight).lh((size * leading).round())
        };
        let t = &mut k.ty;
        t.ui = style(ui, 400.0, 1.43);
        t.ui_medium = style(ui, 550.0, 1.43);
        t.ui_compact = style(ui, 400.0, 1.25);
        t.small = style(small, 400.0, 1.34);
        t.small_medium = style(small, 550.0, 1.34);
        t.body = style(body, 400.0, 1.5);
        t.body_medium = style(body, 550.0, 1.5);
        t.text_small = t.ui;
        t.text_small_medium = t.ui_medium;
        t.text_xsmall = t.small;
        t.text_xsmall_medium = t.small_medium;
        t.mono = style(if touch { 14.0 } else { 13.0 }, 400.0, 1.45).mono();
        (t.ui.line_px() - (ui * 1.43).round()).max(0.0)
    }

    fn control_sizes(&self, k: &mut Kit) {
        let r = k.radius;
        let heights = if self.compact { [20.0, 24.0, 28.0, 32.0, 40.0] } else { [24.0, 30.0, 36.0, 42.0, 48.0] };
        let radii = [r.sm, r.sm, r.md, r.md, r.lg];
        let b = |i: usize, padding_x, icon| ButtonMetrics { height: heights[i], padding_x, radius: radii[i], icon };
        let ib = |i: usize, icon| IconButtonMetrics { size: heights[i], radius: radii[i], icon };
        k.metrics.button = Some(BySize {
            mini: b(0, 8.0, 14.0),
            small: b(1, 10.0, 16.0),
            regular: b(2, 14.0, 16.0),
            large: b(3, 18.0, 18.0),
            extra_large: b(4, 22.0, 20.0),
        });
        k.metrics.icon_button = Some(BySize {
            mini: ib(0, 14.0),
            small: ib(1, 16.0),
            regular: ib(2, 18.0),
            large: ib(3, 20.0),
            extra_large: ib(4, 22.0),
        });
        let field = heights[2];
        k.metrics.field =
            Some(FieldMetrics { height: field, large_height: heights[3], padding_x: 12.0, ..FieldMetrics::kit(k) });
        k.metrics.text_area = Some(TextAreaMetrics { style: k.ty.ui, padding: 12.0 });
        k.metrics.segmented =
            Some(SegmentedMetrics { height: field, padding_x: 14.0, inset: 2.0, ..SegmentedMetrics::kit(k) });
        k.metrics.popup_row = Some(PopupRowMetrics { height: heights[1].max(28.0), radius: r.sm });
        k.metrics.disclosure_header_height = Some(field + 4.0);
        k.metrics.fill_width = true;
        k.metrics.checkbox_size = Some(18.0);
    }
}

#[cfg(test)]
#[path = "brand_tests.rs"]
mod tests;
