use crate::{IslandsTheme, IslandsTokens, IslandsTransition};
use hobel::{Anim, Color, Spring};
use hobel_kit::{
    ButtonMetrics, ButtonPartStyle, ButtonVariant, FieldMetrics, InputPartStyle, Kit,
    PopupBackdrop, PopupListPartStyle, PopupRowMetrics, ScrollBarStyle, StateColors, TabPartStyle,
};

impl IslandsTheme {
    /// Builds a Kit for this scope, including its field, tab, menu and scrollbar overrides.
    pub fn kit(&self) -> Kit {
        let t = self.tokens();
        let m = self.metrics();
        let forced = self.is_forced_colors();
        let mut kit = Kit::neutral(t.frame.luminance() < 0.5);
        if self.touch_controls() {
            kit = kit.with_touch_metrics();
        }
        let target = |height: f32| {
            let scaled = height * self.text_scale();
            if self.touch_controls() {
                scaled.max(m.touch_min)
            } else {
                scaled
            }
        };
        let height = target(m.tab_height);
        let row = target(m.row_height);
        kit.popover_escape = true;
        kit.forced = forced.then_some(t.selection);
        kit.motion.overlay = self.spring(IslandsTransition::Overlay);
        kit.motion.disclosure = self.spring(IslandsTransition::SplitReflow);
        if self.immediate_presence() {
            kit.motion.control = Spring::NONE;
            kit.motion.hover = Some((Anim::INSTANT, Anim::INSTANT));
            kit.motion.press = Some((Anim::INSTANT, Anim::INSTANT));
        }
        if forced {
            kit.elevation = Default::default();
        }
        t.apply(&mut kit, forced);
        kit.radius.sm = m.row_radius;
        kit.radius.md = m.popup_radius;
        kit.metrics.popup_backdrop = Some(PopupBackdrop::NONE);
        kit.metrics.popup_row = Some(PopupRowMetrics {
            height: row,
            radius: m.row_radius,
        });
        kit.metrics.field = Some(FieldMetrics {
            height,
            large_height: target(40.0),
            radius: m.button_radius,
            ..FieldMetrics::kit(&kit)
        });
        let mut sizes = kit
            .metrics
            .button
            .unwrap_or_else(|| ButtonMetrics::kit(&kit));
        sizes.regular.height = height;
        for size in [
            &mut sizes.mini,
            &mut sizes.small,
            &mut sizes.regular,
            &mut sizes.large,
            &mut sizes.extra_large,
        ] {
            size.radius = m.button_radius;
        }
        kit.metrics.button = Some(sizes);
        let input = InputPartStyle::from_kit(&kit)
            .radius(m.button_radius)
            .border_width(1.0)
            .border_color(t.border_active)
            .focus_ring_color(t.border_focus)
            .focus_ring_width(2.0)
            .hover_fill(t.layer_1)
            .placeholder_ink(t.text_muted)
            .min_height(height);
        let outline = button(&kit, t, false);
        let active = t.selection;
        let tab = TabPartStyle::from_kit(&kit)
            .strip_fill(t.island)
            .active_fill(active)
            .hover_fill(t.layer_2)
            .indicator_color(t.border_strong)
            .indicator_thickness(2.0)
            .radius(m.row_radius)
            .height(height);
        let popup = PopupListPartStyle::from_kit(&kit)
            .surface_fill(t.layer_1)
            .border_color(t.border_active)
            .radius(m.popup_radius)
            .row_radius(m.row_radius)
            .row_height(row)
            .focused_row_fill(active)
            .selected_row_fill(active)
            .row_ink(t.text_primary)
            .muted_ink(t.text_secondary);
        let mut bar = ScrollBarStyle::from_kit(&kit)
            .thumb(t.border_active)
            .thumb_hover(t.border_strong);
        if forced {
            bar = bar.always_visible().track(t.frame);
        }
        kit.with_input_part_style(input)
            .with_outline_button_part_style(outline)
            .with_tab_part_style(tab)
            .with_popup_list_part_style(popup)
            .with_scroll_bar_style(bar)
    }

    /// Explicit outlined style for a button using this scope's Kit.
    pub fn outlined_button_part_style(&self, kit: &Kit) -> ButtonPartStyle {
        button(kit, self.tokens(), false)
    }

    /// Apply with `Button::part_style` for a filled action with a contrasting outline.
    pub fn filled_button_part_style(&self, kit: &Kit) -> ButtonPartStyle {
        button(kit, self.tokens(), true)
    }
}

fn button(kit: &Kit, t: IslandsTokens, filled: bool) -> ButtonPartStyle {
    let (variant, fill, ink, edge, hover, pressed) = if filled {
        (
            ButtonVariant::Contrast,
            t.button_fill,
            t.on_button,
            t.on_button,
            t.button_fill,
            t.button_fill,
        )
    } else {
        (
            ButtonVariant::Outline,
            t.island,
            t.text_primary,
            t.border_active,
            t.layer_1,
            t.layer_2,
        )
    };
    ButtonPartStyle::from_kit(kit, variant)
        .rest_fill(fill)
        .hover_fill(hover)
        .press_fill(pressed)
        .disabled_fill(fill)
        .ink(ink)
        .outline_color(edge)
        .outline_width(1.0)
}

impl IslandsTokens {
    fn apply(&self, kit: &mut Kit, forced: bool) {
        let c = &mut kit.c;
        c.page = self.frame;
        c.bg_base = self.island;
        c.bg_deep = self.frame;
        c.layer_01 = self.layer_1;
        c.layer_02 = self.layer_2;
        c.layer_03 = self.layer_2;
        c.layer_04 = self.selection;
        c.surface_base = self.island;
        c.surface_float = self.layer_1;
        c.surface_raised = self.layer_1;
        c.surface_raised_base = self.layer_1;
        c.surface_hover = self.layer_2;
        c.surface_raised_hover = self.layer_2;
        c.surface_disabled = self.island;
        c.hover = self.layer_2;
        c.pressed = if forced { self.island } else { self.selection };
        c.bg_button_neutral = self.layer_1;
        c.bg_accent = self.accent;
        c.bg_contrast = self.button_fill;
        c.bg_icon_button_contrast = self.button_fill;
        c.submit_fg = self.on_button;
        c.submit_icon = self.on_button;
        c.text_contrast = self.on_button;
        c.icon_contrast = self.on_button;
        c.text_base = self.text_primary;
        c.text_strong = self.text_primary;
        c.text_weak = self.text_secondary;
        c.text_muted = self.text_secondary;
        c.text_faint = self.text_muted;
        c.text_accent = self.info;
        c.icon_accent = self.info;
        c.icon_base = self.text_primary;
        c.icon_muted = self.text_secondary;
        c.icon_weaker = self.text_secondary;
        c.icon_faint = self.text_muted;
        c.std_text = self.text_primary;
        c.std_icon = self.text_primary;
        c.std_icon_strong = self.text_primary;
        c.std_border = self.border_active;
        c.border_base = self.border_active;
        c.border_muted = self.border;
        c.border_weak = self.border;
        c.border_strong = self.border_strong;
        c.border_hover = self.border_strong;
        c.border_active = self.border_active;
        c.border_disabled = self.disabled;
        c.border_focus = self.border_focus;
        let status = |ink| StateColors {
            bg: self.layer_1,
            fg: ink,
            border: ink,
            icon: ink,
        };
        c.success = status(self.ok);
        c.warning = status(self.warn);
        c.danger = status(self.danger);
        c.info = status(self.info);
        if forced {
            c.bg_inverse = self.text_primary;
            c.text_inverse = self.frame;
            c.text_invert_strong = self.frame;
            c.icon_inverse = self.frame;
            c.std_icon_invert = self.frame;
            c.knob = self.text_primary;
            c.knob_on = self.selection_ink;
            c.scrim = self.frame;
            c.depth_top = self.frame;
            c.depth_bottom = self.frame;
            c.white = self.text_primary;
            c.black = self.frame;
            c.submit_highlight = Color::TRANSPARENT;
            c.submit_hover = Color::TRANSPARENT;
            c.contrast_hover = Color::TRANSPARENT;
            c.contrast_pressed = Color::TRANSPARENT;
        }
    }
}
