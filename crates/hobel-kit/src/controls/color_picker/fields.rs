//! Editable color channels and hex input using Kit's numeric and text editors.

use std::rc::Rc;

use hobel::{Color, Direction, El, TextEdit, Tx, col, el, row, text};

use super::{Hsv, clamp_hue, unit};
use crate::{Kit, NumberField, NumberFieldState, TextInput};

/// Numeric coordinates shown by a color picker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorEntryMode {
    #[default]
    Rgb,
    Hsv,
}

#[derive(Clone, Copy)]
enum Channel {
    Red,
    Green,
    Blue,
    Hue,
    Saturation,
    Value,
    Alpha,
}

impl Channel {
    const ALL: [Self; 7] = [Self::Red, Self::Green, Self::Blue, Self::Hue, Self::Saturation, Self::Value, Self::Alpha];

    fn label(self) -> &'static str {
        match self {
            Self::Red => "Red",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::Hue => "Hue",
            Self::Saturation => "Saturation",
            Self::Value => "Value",
            Self::Alpha => "Opacity",
        }
    }

    fn max(self) -> f64 {
        match self {
            Self::Red | Self::Green | Self::Blue => 255.0,
            Self::Hue => 360.0,
            _ => 100.0,
        }
    }

    fn numeric(self, hsv: Hsv, alpha: f32) -> f64 {
        match self {
            Self::Red | Self::Green | Self::Blue => f64::from(hsv.to_srgb8()[self as usize]),
            Self::Hue => f64::from(hsv.h.round()),
            Self::Saturation => f64::from((hsv.s * 100.0).round()),
            Self::Value => f64::from((hsv.v * 100.0).round()),
            Self::Alpha => f64::from((alpha * 100.0).round()),
        }
    }
}

/// Color value plus the editors for numeric and hexadecimal entry.
///
/// Updates from the spectrum, a swatch, or app state should call [`Self::set_hsv`]
/// or [`Self::set_color`] to keep all editors in sync.
#[derive(Clone)]
pub struct ColorPickerState {
    hsv: Hsv,
    alpha: f32,
    hex: TextEdit,
    channels: [NumberFieldState; 7],
}

impl ColorPickerState {
    pub fn new(color: Color) -> Self {
        let hsv = Hsv::from_color(color);
        let alpha = unit(color.a);
        Self {
            hsv,
            alpha,
            hex: TextEdit::new(hsv.hex()),
            channels: Channel::ALL.map(|channel| NumberFieldState::new(Some(channel.numeric(hsv, alpha)))),
        }
    }

    pub fn color(&self) -> Color {
        self.hsv.to_color().alpha(self.alpha)
    }

    pub fn hsv(&self) -> Hsv {
        self.hsv
    }

    pub fn set_color(&mut self, color: Color) {
        self.alpha = unit(color.a);
        self.set_hsv(Hsv::from_color(color).keep_hue(self.hsv));
    }

    pub fn set_hsv(&mut self, hsv: Hsv) {
        self.hsv = Hsv { h: clamp_hue(hsv.h), s: unit(hsv.s), v: unit(hsv.v) };
        self.sync_entries();
    }

    fn sync_entries(&mut self) {
        let hex = self.hsv.hex();
        if self.hex.text != hex {
            self.hex.replace_text(hex);
        }
        for channel in Channel::ALL {
            let value = channel.numeric(self.hsv, self.alpha);
            let field = &mut self.channels[channel as usize];
            if field.value() != Some(value) || field.is_invalid() {
                field.set_value(Some(value));
            }
        }
    }

    fn apply_hex(&mut self) {
        if let Some(hsv) = Hsv::from_hex(&self.hex.text) {
            self.hsv = hsv.keep_hue(self.hsv);
        }
        self.sync_entries();
    }

    fn apply_channel(&mut self, channel: Channel, value: f64) {
        let value = value.clamp(0.0, channel.max());
        if value == channel.numeric(self.hsv, self.alpha) {
            return;
        }
        match channel {
            Channel::Red | Channel::Green | Channel::Blue => {
                let mut rgb = self.hsv.to_srgb8();
                rgb[channel as usize] = value.round() as u8;
                self.hsv = Hsv::from_srgb8(rgb).keep_hue(self.hsv);
            }
            Channel::Hue => self.hsv.h = value as f32,
            Channel::Saturation => self.hsv.s = (value / 100.0) as f32,
            Channel::Value => self.hsv.v = (value / 100.0) as f32,
            Channel::Alpha => self.alpha = (value / 100.0) as f32,
        }
        self.sync_entries();
    }
}

/// Preview and editable color values for use alongside the spectrum or on their own.
pub struct ColorFields<'a> {
    key: String,
    state: &'a ColorPickerState,
    mode: ColorEntryMode,
    alpha: bool,
}

impl<'a> ColorFields<'a> {
    pub fn new(key: impl Into<String>, state: &'a ColorPickerState) -> Self {
        Self { key: key.into(), state, mode: ColorEntryMode::Rgb, alpha: false }
    }

    pub fn mode(mut self, mode: ColorEntryMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn alpha(mut self, show: bool) -> Self {
        self.alpha = show;
        self
    }

    pub fn build<S: 'static>(
        self,
        kit: &Kit,
        lens: impl for<'s> Fn(&'s mut S) -> &'s mut ColorPickerState + 'static,
    ) -> El {
        let lens: Rc<ColorLens<S>> = Rc::new(lens);
        let edit_lens = Rc::clone(&lens);
        let commit_lens = Rc::clone(&lens);
        let commit = move |s: &mut S, _: &mut Tx| commit_lens(s).apply_hex();
        let hex = TextInput::new(&self.state.hex)
            .label("Hex color")
            .width(None)
            .text_byte_order(true)
            .on_edit(move |s: &mut S| &mut edit_lens(s).hex)
            .on_submit(commit.clone())
            .on_blur(commit)
            .build(kit)
            .dir(Direction::Ltr)
            .key(format!("{}-hex", self.key));
        let color = if self.alpha { self.state.color() } else { self.state.hsv.to_color() };

        let mut channels = row().w_full().gap(6.0);
        for channel in match self.mode {
            ColorEntryMode::Rgb => [Channel::Red, Channel::Green, Channel::Blue],
            ColorEntryMode::Hsv => [Channel::Hue, Channel::Saturation, Channel::Value],
        } {
            channels = channels.child(self.channel(channel, kit, Rc::clone(&lens)));
        }
        let mut fields = col().w_full().gap(8.0).child(channels);
        if self.alpha {
            fields = fields.child(self.channel(Channel::Alpha, kit, lens));
        }
        fields.child(
            row()
                .w_full()
                .gap(8.0)
                .items_end()
                .child(preview(color, kit))
                .child(col().min_w(0.0).grow(1.0).gap(3.0).child(caption("Hex", kit)).child(hex)),
        )
    }

    fn channel<S: 'static>(&self, channel: Channel, kit: &Kit, lens: Rc<ColorLens<S>>) -> El {
        let label = channel.label();
        let edit_lens = Rc::clone(&lens);
        let mut field = NumberField::new(&self.state.channels[channel as usize])
            .label(label)
            .width(None)
            .integer()
            .range(0.0..=channel.max())
            .allow_empty(false)
            .on_edit(move |s: &mut S| &mut edit_lens(s).channels[channel as usize])
            .on_commit(move |s: &mut S, value| {
                if let Some(value) = value {
                    lens(s).apply_channel(channel, value);
                }
            });
        if matches!(channel, Channel::Saturation | Channel::Value | Channel::Alpha) {
            field = field.suffix("%");
        }
        let field = field.build(kit).key(format!("{}-{}", self.key, label.to_lowercase()));
        col().min_w(0.0).grow(1.0).gap(3.0).child(caption(label, kit)).child(field)
    }
}

type ColorLens<S> = dyn for<'s> Fn(&'s mut S) -> &'s mut ColorPickerState;

fn caption(label: &str, kit: &Kit) -> El {
    text(label).font(kit.ty.small).color(kit.c.text_muted).a11y_hidden()
}

fn preview(color: Color, kit: &Kit) -> El {
    let size = kit.field_metrics().height;
    let half = size * 0.5;
    let base = kit.c.surface_base;
    let checker = kit.c.text_base.alpha(0.30);
    el().key("color-preview")
        .size(size, size)
        .radius(kit.radius.sm)
        .fill(base)
        .outline(1.0, -1.0, kit.c.border_weak)
        .child(el().absolute(0.0, half).size(half, half).fill(checker))
        .child(el().absolute(half, 0.0).size(half, half).fill(checker))
        .child(el().absolute(0.0, 0.0).size(size, size).fill(color).radius(kit.radius.sm))
        .a11y_hidden()
}
