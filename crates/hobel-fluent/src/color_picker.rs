//! Fluent layout for Kit's color spectrum, swatches and value editors.

use std::rc::Rc;

use hobel::{El, col};
use hobel_kit::{ColorEntryMode, ColorFields, ColorPickerState, Hsv, Kit};

/// A spectrum picker with named swatches, editable color values and a preview.
pub struct ColorPicker<'a> {
    key: String,
    label: String,
    state: &'a ColorPickerState,
    size: (f32, f32),
    mode: ColorEntryMode,
    alpha: bool,
    swatches: Vec<(String, Hsv)>,
}

impl<'a> ColorPicker<'a> {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        state: &'a ColorPickerState,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            state,
            size: (256.0, 164.0),
            mode: ColorEntryMode::Rgb,
            alpha: false,
            swatches: Vec::new(),
        }
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = (
            if width.is_finite() {
                width.max(216.0)
            } else {
                256.0
            },
            if height.is_finite() {
                height.max(48.0)
            } else {
                164.0
            },
        );
        self
    }

    pub fn entry_mode(mut self, mode: ColorEntryMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn alpha(mut self, show: bool) -> Self {
        self.alpha = show;
        self
    }

    pub fn swatches(mut self, named: impl IntoIterator<Item = (impl Into<String>, Hsv)>) -> Self {
        self.swatches = named
            .into_iter()
            .map(|(name, hsv)| (name.into(), hsv))
            .collect();
        self
    }

    pub fn build<S: 'static>(
        self,
        kit: &Kit,
        lens: impl for<'s> Fn(&'s mut S) -> &'s mut ColorPickerState + 'static,
    ) -> El {
        let lens = Rc::new(lens);
        let spectrum_lens = Rc::clone(&lens);
        let spectrum = hobel_kit::ColorPicker::new(self.state.hsv())
            .size(self.size.0, self.size.1)
            .named_swatches(self.swatches)
            .on_change(move |s: &mut S, hsv, _| spectrum_lens(s).set_hsv(hsv))
            .build(kit)
            .key(format!("{}-spectrum", self.key));
        let fields = ColorFields::new(&self.key, self.state)
            .mode(self.mode)
            .alpha(self.alpha)
            .build(kit, move |s| lens(s));
        col()
            .key(self.key)
            .role("group")
            .label(self.label)
            .w(self.size.0)
            .gap(12.0)
            .child(spectrum)
            .child(fields)
    }
}
