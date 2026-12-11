//! Stateful widgets sharing Hobel Kit's input, overlay placement and accessibility behavior.
//! Build them with [`FluentTheme::kit`] and attach their overlay layer at the window root.
use crate::{FluentElevation, FluentTheme};
use hobel_kit::Kit;
pub use hobel_kit::{
    Badge, BadgeVariant, Checkbox, ColorPicker, Combobox, ComboboxOption, ComboboxState, DateField,
    DateFieldState, DatePicker, DatePickerState, DateValue, Dialog, Divider, FileNode, FileTree,
    Hsv, List, ListItem, Menu, MenuItem, NumberField, NumberFieldState, Progress, RadioGroup,
    RadioItem, Select, Slider, SortableGroup, SortableItem, SortableKeyboardMode, SortableList,
    SortableMove, SortableState, TextArea as TextAreaInput, TextInput, TimeField, TimeFieldState,
    TimeValue, Tooltip, Tree, TreeItem, TreeModel, context_menu,
};

impl FluentTheme {
    /// Resolve the shared widget skins against the same palette as the Fluent shell.
    pub fn kit(&self, dark: bool) -> Kit {
        let mut kit = Kit::neutral(dark);
        kit.ty.ui = self.body_style();
        kit.ty.ui_compact = Self::BODY;
        kit.ty.ui_medium = Self::BUTTON;
        kit.ty.text_small = Self::BODY;
        if self.overlay_elevation == FluentElevation::Flat && !self.forced_colors() {
            kit.elevation.md.clear();
            kit.elevation.overlay.clear();
        }
        kit.metrics.checkbox = Some(hobel_kit::CheckboxColors {
            fill: self.accent,
            border: self.accent,
            mark: self.on_accent,
        });
        kit.metrics.select = Some(hobel_kit::SelectMetrics {
            chevron: 12.0,
            chevron_box: 16.0,
        });
        kit.metrics.divider_thickness = Some(1.0);
        kit.metrics.field = Some(hobel_kit::FieldMetrics {
            height: 32.0,
            large_height: 40.0,
            padding_x: 10.0,
            radius: 4.0,
            ..hobel_kit::FieldMetrics::kit(&kit)
        });
        kit.metrics.text_area = Some(hobel_kit::TextAreaMetrics {
            style: Self::BODY,
            padding: 10.0,
        });
        kit.metrics.radio_dot_diameter = Some(5.0);
        kit.metrics.slider_colors = Some(hobel_kit::SliderColors {
            track: self.stroke,
            thumb: self.button_fill,
            center: self.accent,
        });
        kit.ty.small = Self::CAPTION;
        kit.ty.small_medium = hobel::TextStyle::new(12.0, 600.0).lh(16.0);
        kit.metrics.popup_row = Some(hobel_kit::PopupRowMetrics {
            height: 32.0,
            radius: 4.0,
        });
        kit.metrics.dialog = Some(hobel_kit::DialogMetrics {
            radius: 8.0,
            padding: 24.0,
            title: Some(Self::SUBTITLE),
        });
        let c = &mut kit.c;
        c.page = self.canvas;
        c.bg_base = self.canvas;
        c.bg_deep = self.canvas;
        c.layer_01 = self.surface;
        c.layer_02 = self.button_fill;
        c.layer_03 = self.hover;
        c.layer_04 = self.pressed;
        c.surface_base = self.surface;
        c.surface_float = self.surface;
        c.surface_raised = self.surface;
        c.surface_raised_base = self.surface;
        c.surface_hover = self.hover;
        c.surface_raised_hover = self.hover;
        c.hover = self.text.alpha(0.09);
        c.pressed = self.pressed;
        c.bg_accent = self.accent;
        c.bg_contrast = self.accent;
        c.text_contrast = self.on_accent;
        c.icon_contrast = self.on_accent;
        c.knob_on = self.on_accent;
        c.contrast_hover = self.on_accent.alpha(0.06);
        c.contrast_pressed = self.on_accent.alpha(0.12);
        c.std_icon_invert = self.on_accent;
        c.std_icon_strong = self.accent;
        c.std_text = self.text;
        c.border_strong = self.secondary_text;
        c.std_icon = self.text;
        c.std_border = self.stroke;
        c.border_muted = self.field_stroke;
        c.border_disabled = self.disabled_text;
        c.text_weak = self.secondary_text;
        c.icon_weaker = self.secondary_text;
        c.bg_button_neutral = self.button_fill;
        c.text_accent = self.accent;
        c.icon_accent = self.accent;
        c.text_base = self.text;
        c.text_strong = self.text;
        c.text_muted = self.secondary_text;
        c.text_faint = self.secondary_text;
        c.icon_base = self.text;
        c.icon_muted = self.secondary_text;
        c.border_base = self.stroke;
        c.border_weak = self.stroke;
        c.border_active = self.accent;
        c.border_focus = self.accent;
        c.submit_fg = self.on_accent;
        c.text_inverse = self.on_accent;
        c.text_invert_strong = self.on_accent;
        kit.forced = self.forced_colors.then_some(self.accent);
        kit.popover_escape = true;
        kit
    }
}
