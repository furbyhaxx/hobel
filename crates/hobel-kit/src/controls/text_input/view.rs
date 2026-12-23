//! Assembles the shared single-line input and its trailing accessories.

use crate::{Kit, State};
use hobel::{El, el, icon, row};

use super::{ActionButton, TextInput, action_button, editor_input, input_shell, name_field, trailing_slot};

impl TextInput {
    pub fn build(self, k: &Kit) -> El {
        let plain = self.plain;
        let state = self.state;
        let focused = self.edit.focused;
        let part = (!plain).then_some(self.part_style.or(k.metrics.input_part)).flatten();
        self.build_with(k, None, |el, invalid, _| input_shell(k, el, plain, state, invalid, focused, part))
    }

    /// Builds the existing editor with optional field semantics and a custom surface.
    /// The painter receives the box, whether it is invalid, and whether it is disabled.
    pub fn build_with(
        mut self,
        k: &Kit,
        binding: Option<&crate::FieldBinding>,
        paint: impl FnOnce(El, bool, bool) -> El,
    ) -> El {
        let c = &k.c;
        let disabled = self.state == State::Disabled;
        let invalid = self.invalid || binding.is_some_and(crate::FieldBinding::is_invalid);
        let part = (!self.plain).then_some(self.part_style.or(k.metrics.input_part)).flatten();
        let red = invalid && !disabled && (k.invalid_text || self.plain);
        let ink = part.map_or(if red { c.danger.fg } else { c.text_base }, |s| s.ink.color());
        let hint = part.map_or(if red { c.danger.fg } else { c.text_faint }, |s| s.placeholder_ink.color());
        let style = self.style.unwrap_or(k.ty.ui_compact);
        let m = k.field_metrics();
        let base: f32 = if self.large { m.large_height } else { m.height };
        let height = self.height.map_or_else(|| base.max(style.line_px() + 12.0), |h| h.max(style.line_px()));
        let (height, padding_x, padding_y) = part.map_or((height, m.padding_x, 0.0), |s| {
            let py = s.padding_y.to_f32();
            let h = self.height.unwrap_or_default().max(s.min_height.to_f32()).max(style.line_px() + 2.0 * py);
            (h, s.padding_x.to_f32(), py)
        });
        let field = editor_input(k, &self.edit, style, ink, self.placeholder.clone(), hint)
            .single_line()
            .grow(1.0)
            .shrink()
            .min_w(0.0);
        let field = if crate::mobile::touch_metrics(k) {
            let slack = ((height - style.line_px()) / 2.0).max(0.0);
            field.hit_outset_sides(0.0, slack, 0.0, slack)
        } else {
            field
        };
        let mut field =
            name_field(field, self.label.as_deref(), &self.placeholder, self.description.as_deref(), disabled)
                .invalid(invalid)
                .read_only(self.read_only);
        field = match binding {
            Some(binding) => binding.bind(field).invalid(invalid),
            None => field,
        };
        if self.secure {
            field = field.secure();
        }
        if let Some(mode) = self.auto_complete {
            field = field.auto_complete(mode);
        }
        if let Some(key) = self.active.clone() {
            field = field.active_descendant(key);
        }
        let clear = std::mem::take(&mut self.edits.clear);
        let field = self.edits.apply(field, disabled);
        // The value stops at the box's padding: a placeholder or value longer than the box is cut
        // there, as an `input` cuts its own text, rather than running on to the border.
        let mut value = row().key("value").grow(1.0).shrink().min_w(0.0).gap(6.0).center_y().clip_rounded(0.0);
        if let Some(i) = self.leading {
            value = value.child(
                el().key("leading")
                    .pl(padding_x)
                    .center()
                    .child(icon(i, self.leading_size).color(c.icon_muted))
                    .a11y_hidden(),
            );
        } else if part.is_some() {
            value = value.pl(padding_x);
        } else {
            // With the 6 point gap after it, the text starts `padding_x` in (6 at least).
            value = value.child(el().w((padding_x - 6.0).max(0.0)));
        }
        value = value.child(field);
        // The editor inside carries the name; the box only routes presses to it.
        let mut e = row().role("textbox").h(height).pr(padding_x).py(padding_y).gap(8.0).child(value);
        e = match crate::controls::field_width(k, self.width) {
            Some(w) => e.w(w),
            None => e.w_full(),
        };
        if let Some(t) = self.trailing {
            e = e.child(trailing_slot(t));
        }
        if (self.copy && !(self.secure || self.edit.is_secure())) || (self.clear && !(self.edit.text.is_empty() && self.copy_acts.is_empty())) {
            let touch = crate::mobile::touch_metrics(k);
            let (label, glyph, side, radius) = if self.clear {
                (hobel::Label::Clear, k.glyph.clear, 28.0, k.radius.md)
            } else {
                (hobel::Label::Copy, k.glyph.copy, if touch { 28.0 } else { 20.0 }, k.radius.sm)
            };
            let mut b = action_button(
                k,
                ActionButton { key: "action", label, glyph, side, radius, icon_color: c.icon_muted },
                disabled,
                if self.clear && self.copy_acts.is_empty() { clear } else { self.copy_acts },
            )
            .self_center()
            // Inside, clear of the field's edge it sits on (`text-input.css`, opencode#64909).
            .focus_ring(2.0, -2.0, c.border_focus);
            if self.clear {
                b = b.mr(-m.padding_x);
            }
            if touch {
                b = b.hit_outset((44.0 - side) / 2.0);
            }
            e = e.child(b);
        }
        paint(e, invalid, disabled)
    }
}
