use crate::{IslandsTheme, IslandsTransition};
use hobel::{Color, El, Icon, TextStyle, Tx, col, el, icon, row, text};
use hobel_kit::{Button, ButtonVariant, Kit};

impl IslandsTheme {
    /// An outlined action using this scope's Kit. Attach a press handler before building it.
    pub fn outlined_button(self, kit: &Kit, label: impl Into<String>) -> Button {
        Button::new(label)
            .variant(ButtonVariant::Outline)
            .part_style(self.outlined_button_part_style(kit))
    }
    /// A contrasting primary action.
    pub fn filled_button(self, kit: &Kit, label: impl Into<String>) -> Button {
        Button::new(label)
            .variant(ButtonVariant::Contrast)
            .part_style(self.filled_button_part_style(kit))
    }
    /// A selectable list row with a reserved 16-point status slot.
    pub fn list_row(self, label: impl Into<String>, status: Option<&'static Icon>, selected: bool) -> El {
        let t = self.tokens();
        let m = self.metrics();
        let label = label.into();
        let ink = if selected { t.selection_ink } else { t.text_primary };
        let mut slot = el().size(16., 16.);
        if let Some(glyph) = status {
            slot = slot.child(icon(glyph, 16.).color(ink));
        }
        let body = row()
            .center_y()
            .w_full()
            .px(8.)
            .gap(8.)
            .h(m.row_height * self.text_scale())
            .radius(m.row_radius)
            .role("option")
            .focusable(true)
            .label(label.clone())
            .focus_selected(selected)
            .children([slot, text(label).font(self.ui(13.)).color(ink).min_w(0.).truncate()]);
        if selected {
            body.fill(t.selection)
        } else {
            self.interactive(body)
        }
    }
    /// An indented tree row. The root level is one. Pass `None` for a leaf.
    pub fn tree_row(
        self,
        label: impl Into<String>,
        status: Option<&'static Icon>,
        selected: bool,
        level: u32,
        expanded: Option<bool>,
    ) -> El {
        let level = level.max(1);
        let row = self
            .list_row(label, status, selected)
            .role("treeitem")
            .level(level)
            .pl(8. + (level - 1) as f32 * 16.);
        if let Some(open) = expanded {
            row.expanded(open)
        } else {
            row
        }
    }
    /// A square tile, with a caller-provided glyph or other content.
    pub fn tile(self, body: El) -> El {
        let m = self.metrics();
        self.interactive(
            row()
                .size(m.tile_size, m.tile_size)
                .center()
                .radius(m.tile_radius)
                .child(body),
        )
    }
    /// A raised card with a single leading accent, never a four-sided outline.
    pub fn accent_card(self, accent: Color, body: El) -> El {
        let t = self.tokens();
        let accent = if self.is_forced_colors() {
            t.text_primary
        } else {
            accent
        };
        col()
            .fill(t.layer_1)
            .radius(self.metrics().tile_radius)
            .border_sides([0., 0., 0., 3.], accent)
            .padding(10.)
            .child(body)
    }
    /// Surface for menus, popups and pickers; the host supplies the focus and dismissal policy.
    pub fn popup(self, body: El) -> El {
        let t = self.tokens();
        col()
            .fill(t.layer_1)
            .border(1., t.border_active)
            .radius(self.metrics().popup_radius)
            .padding(4.)
            .transition(self.transition(IslandsTransition::Overlay))
            .child(body)
    }
    pub(crate) fn ui(self, points: f32) -> TextStyle {
        TextStyle::new(points * self.text_scale(), 400.)
    }
    pub(crate) fn interactive(self, body: El) -> El {
        let t = self.tokens();
        let anim = self.animation(IslandsTransition::Overlay);
        body.hover_fill(t.layer_2)
            .hover_border(t.border_active)
            .hover_motion(anim, anim)
            .focus_ring(2., -2., t.border_focus)
    }
    pub(crate) fn glyph_button<S: 'static>(
        self,
        glyph: &'static Icon,
        label: impl Into<String>,
        action: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let label = label.into();
        let t = self.tokens();
        self.interactive(
            row()
                .size(24., 24.)
                .center()
                .radius(4.)
                .role("button")
                .focusable(true)
                .label(label.clone())
                .help(label)
                .child(icon(glyph, 16.).color(t.text_primary))
                .on_press_tx(action),
        )
    }
}
