//! Hashable component skins, resolved at the control that consumes them.

use hobel::{Color, El};

use crate::{ButtonSkin, ButtonVariant, ControlSize, Kit, PopupRowMetrics, ScrollBarStyle, over};

/// A nonnegative length stored in quarter-points for use in memo keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct QuarterPt(u16);

impl QuarterPt {
    /// Rounds to the nearest quarter-point. Negative and NaN values become zero; large
    /// values saturate at 16,383.75 points.
    pub fn new(points: f32) -> Self {
        Self((points.max(0.0) * 4.0).round() as u16)
    }

    /// The quantized length in points.
    pub const fn to_f32(self) -> f32 {
        self.0 as f32 * 0.25
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PartColor([u32; 4]);

impl PartColor {
    pub(crate) const fn new(c: Color) -> Self {
        Self([c.r.to_bits(), c.g.to_bits(), c.b.to_bits(), c.a.to_bits()])
    }

    pub(crate) const fn color(self) -> Color {
        let [r, g, b, a] = self.0;
        Color { r: f32::from_bits(r), g: f32::from_bits(g), b: f32::from_bits(b), a: f32::from_bits(a) }
    }
}

macro_rules! part_builders {
    ($convert:ident, $input:ty; $($doc:literal $part:ident),+ $(,)?) => {
        $(
            #[doc = $doc]
            pub fn $part(mut self, value: $input) -> Self {
                self.$part = $convert::new(value);
                self
            }
        )+
    };
}

/// A flat skin for boxed [`TextInput`](crate::TextInput) and [`TextArea`](crate::TextArea) controls.
/// Dimensions round to quarter-points; colors retain their linear RGBA bits.
///
/// ```
/// use hobel_kit::{InputPartStyle, Kit};
/// let kit = Kit::neutral(true);
/// let input = InputPartStyle::from_kit(&kit).radius(6.0).min_height(32.0);
/// let kit = kit.with_input_part_style(input);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InputPartStyle {
    pub(crate) rest_fill: PartColor,
    pub(crate) hover_fill: PartColor,
    pub(crate) focus_fill: PartColor,
    pub(crate) invalid_fill: PartColor,
    pub(crate) border_color: PartColor,
    pub(crate) border_width: QuarterPt,
    pub(crate) radius: QuarterPt,
    pub(crate) focus_ring_color: PartColor,
    pub(crate) focus_ring_width: QuarterPt,
    pub(crate) ink: PartColor,
    pub(crate) placeholder_ink: PartColor,
    pub(crate) padding_x: QuarterPt,
    pub(crate) padding_y: QuarterPt,
    pub(crate) min_height: QuarterPt,
}

impl InputPartStyle {
    /// Seeds a skin from the palette and regular single-line field metrics, ignoring installed parts.
    pub fn from_kit(kit: &Kit) -> Self {
        let c = &kit.c;
        let m = kit.field_metrics();
        Self {
            rest_fill: PartColor::new(c.bg_base),
            hover_fill: PartColor::new(over(c.hover, c.bg_base)),
            focus_fill: PartColor::new(c.bg_base),
            invalid_fill: PartColor::new(c.bg_base),
            border_color: PartColor::new(c.border_base),
            border_width: QuarterPt::new(1.0),
            radius: QuarterPt::new(m.radius),
            focus_ring_color: PartColor::new(c.border_focus),
            focus_ring_width: QuarterPt::new(m.focus_width),
            ink: PartColor::new(c.text_base),
            placeholder_ink: PartColor::new(c.text_faint),
            padding_x: QuarterPt::new(m.padding_x),
            padding_y: QuarterPt::new(6.0),
            min_height: QuarterPt::new(m.height),
        }
    }

    part_builders!(PartColor, Color;
        "Sets the idle fill." rest_fill,
        "Sets the fill under the pointer." hover_fill,
        "Sets the focused fill." focus_fill,
        "Sets the invalid fill, which takes precedence over hover and focus." invalid_fill,
        "Sets the border color." border_color,
        "Sets the keyboard focus ring color." focus_ring_color,
        "Sets the text ink." ink,
        "Sets the placeholder ink." placeholder_ink,
    );
    part_builders!(QuarterPt, f32;
        "Sets the border width in points." border_width,
        "Sets the corner radius in points." radius,
        "Sets the focus ring width in points." focus_ring_width,
        "Sets horizontal padding in points." padding_x,
        "Sets vertical padding in points." padding_y,
        "Sets the minimum field height in points." min_height,
    );
}

/// A flat skin for [`Button`](crate::Button) and [`IconButton`](crate::IconButton).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ButtonPartStyle {
    pub(crate) rest_fill: PartColor,
    pub(crate) hover_fill: PartColor,
    pub(crate) press_fill: PartColor,
    pub(crate) disabled_fill: PartColor,
    pub(crate) outline_color: PartColor,
    pub(crate) outline_width: QuarterPt,
    pub(crate) ink: PartColor,
    pub(crate) radius: QuarterPt,
    pub(crate) height: QuarterPt,
    pub(crate) padding_x: QuarterPt,
}

impl ButtonPartStyle {
    /// Seeds a flat skin from the variant palette and regular button metrics, ignoring installed parts.
    pub fn from_kit(kit: &Kit, variant: ButtonVariant) -> Self {
        let m = kit.button_metrics(ControlSize::Regular);
        let s = ButtonSkin::resolve(kit, variant, false);
        let (width, outline) = s.ring.unwrap_or((0.0, Color::TRANSPARENT));
        Self {
            rest_fill: PartColor::new(s.fill),
            hover_fill: PartColor::new(over(s.hover, s.fill)),
            press_fill: PartColor::new(over(s.pressed, s.fill)),
            disabled_fill: PartColor::new(s.fill),
            outline_color: PartColor::new(outline),
            outline_width: QuarterPt::new(width),
            ink: PartColor::new(s.ink),
            radius: QuarterPt::new(m.radius),
            height: QuarterPt::new(m.height),
            padding_x: QuarterPt::new(m.padding_x),
        }
    }

    part_builders!(PartColor, Color;
        "Sets the idle fill." rest_fill,
        "Sets the fill under the pointer." hover_fill,
        "Sets the fill while pressed." press_fill,
        "Sets the disabled fill." disabled_fill,
        "Sets the outline color." outline_color,
        "Sets the label and icon ink." ink,
    );
    part_builders!(QuarterPt, f32;
        "Sets the outline width in points." outline_width,
        "Sets the corner radius in points." radius,
        "Sets the height in points, also used as an icon button's width." height,
        "Sets a text button's horizontal padding in points." padding_x,
    );
}

/// A skin for a [`TabStrip`](crate::TabStrip) and its tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabPartStyle {
    pub(crate) strip_fill: PartColor,
    pub(crate) active_fill: PartColor,
    pub(crate) hover_fill: PartColor,
    pub(crate) inactive_fill: PartColor,
    pub(crate) indicator_color: PartColor,
    pub(crate) indicator_thickness: QuarterPt,
    pub(crate) radius: QuarterPt,
    pub(crate) height: QuarterPt,
    pub(crate) padding_x: QuarterPt,
    pub(crate) ink: PartColor,
}

impl TabPartStyle {
    /// Seeds a skin from the palette and single-line tab geometry, ignoring installed parts.
    pub fn from_kit(kit: &Kit) -> Self {
        let c = &kit.c;
        Self {
            strip_fill: PartColor::new(c.bg_deep),
            active_fill: PartColor::new(c.pressed),
            hover_fill: PartColor::new(c.hover),
            inactive_fill: PartColor::new(Color::TRANSPARENT),
            indicator_color: PartColor::new(c.bg_accent),
            indicator_thickness: QuarterPt::default(),
            radius: QuarterPt::new(6.0),
            height: QuarterPt::new(28.0),
            padding_x: QuarterPt::new(6.0),
            ink: PartColor::new(c.text_base),
        }
    }

    part_builders!(PartColor, Color;
        "Sets the strip's background fill." strip_fill,
        "Sets the active tab fill." active_fill,
        "Sets the hovered tab fill." hover_fill,
        "Sets the inactive tab fill." inactive_fill,
        "Sets the active indicator color." indicator_color,
        "Sets the tab label and icon ink." ink,
    );
    part_builders!(QuarterPt, f32;
        "Sets the active indicator's thickness in points; zero hides it." indicator_thickness,
        "Sets the tab corner radius in points." radius,
        "Sets the single-line tab height in points." height,
        "Sets the tab's horizontal padding in points." padding_x,
    );
}

/// A skin for option rows and the list surface in a [`PopupList`](crate::PopupList),
/// [`Combobox`](crate::Combobox), or [`Select`](crate::Select).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PopupListPartStyle {
    pub(crate) surface_fill: PartColor,
    pub(crate) border_color: PartColor,
    pub(crate) border_width: QuarterPt,
    pub(crate) radius: QuarterPt,
    pub(crate) row_height: QuarterPt,
    pub(crate) row_radius: QuarterPt,
    pub(crate) focused_row_fill: PartColor,
    pub(crate) selected_row_fill: PartColor,
    pub(crate) row_ink: PartColor,
    pub(crate) muted_ink: PartColor,
}

impl PopupListPartStyle {
    /// Seeds a skin from the raised surface, palette and popup row metrics, ignoring installed parts.
    pub fn from_kit(kit: &Kit) -> Self {
        let c = &kit.c;
        let m = kit.popup_row_metrics();
        Self {
            surface_fill: PartColor::new(c.surface_raised),
            border_color: PartColor::new(kit.alpha(c.std_border, 0.5)),
            border_width: QuarterPt::new(1.0),
            radius: QuarterPt::new(kit.radius.md),
            row_height: QuarterPt::new(m.height),
            row_radius: QuarterPt::new(m.radius),
            focused_row_fill: PartColor::new(c.hover),
            selected_row_fill: PartColor::new(c.hover),
            row_ink: PartColor::new(c.text_base),
            muted_ink: PartColor::new(c.text_weak),
        }
    }

    part_builders!(PartColor, Color;
        "Sets the list surface fill." surface_fill,
        "Sets the surface border color." border_color,
        "Sets the fill of the keyboard-highlighted row." focused_row_fill,
        "Sets the fill of the selected row when it is not highlighted." selected_row_fill,
        "Sets the primary row ink." row_ink,
        "Sets the ink of descriptions, headings and the empty state." muted_ink,
    );
    part_builders!(QuarterPt, f32;
        "Sets the surface border width in points." border_width,
        "Sets the surface corner radius in points." radius,
        "Sets the row height in points." row_height,
        "Sets the row corner radius in points." row_radius,
    );

    pub(crate) fn row_metrics(self) -> PopupRowMetrics {
        PopupRowMetrics { height: self.row_height.to_f32().max(1.0), radius: self.row_radius.to_f32() }
    }

    pub(crate) fn paint(self, k: &Kit, el: El, blur: Option<f32>, fill: Option<Color>) -> El {
        let color = self.surface_fill.color();
        k.apply_popup_surface(el.radius(self.radius.to_f32()), color, blur, fill.or(Some(color)))
            .border(self.border_width.to_f32(), self.border_color.color())
    }
}

impl Kit {
    /// Supplies the default skin for boxed text inputs and text areas built with this kit.
    pub fn with_input_part_style(mut self, style: InputPartStyle) -> Self {
        self.metrics.input_part = Some(style);
        self
    }

    /// Supplies the default skin for outlined text buttons built with this kit.
    pub fn with_outline_button_part_style(mut self, style: ButtonPartStyle) -> Self {
        self.metrics.outline_button_part = Some(style);
        self
    }

    /// Supplies the default skin for tab strips built with this kit.
    pub fn with_tab_part_style(mut self, style: TabPartStyle) -> Self {
        self.metrics.tab_part = Some(style);
        self
    }

    /// Supplies the default skin for popup lists, including those in selects and comboboxes.
    pub fn with_popup_list_part_style(mut self, style: PopupListPartStyle) -> Self {
        self.metrics.popup_list_part = Some(style);
        self
    }

    /// Supplies the default skin for scroll bars resolved from this kit.
    pub fn with_scroll_bar_style(mut self, style: ScrollBarStyle) -> Self {
        self.metrics.scroll_bar_style = Some(style);
        self
    }
}

#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;
