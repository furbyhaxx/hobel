use hobel::{Color, Icon, TextStyle};

use crate::Kit;

/// A tree's metrics and colours. [`TreeStyle::from_kit`] takes them from the theme; the builder
/// methods set the rest (an editor's file tree, say, with folders that show only a chevron).
#[derive(Clone, Copy, Debug)]
pub struct TreeStyle {
    pub row_height: f32,
    /// Points each level steps in.
    pub indent: f32,
    /// Space at the row's ends.
    pub padding: f32,
    /// Hairlines down each level's indent.
    pub guides: bool,
    pub guide: Color,
    pub selected: Color,
    pub(super) hover: Color,
    pub(super) gap: f32,
    pub(super) radius: f32,
    pub(super) label: TextStyle,
    pub(super) label_rest: Color,
    pub(super) label_selected: Color,
    pub(super) label_fade: Option<f32>,
    pub(super) chevron_only: bool,
    pub(super) chevron: Option<&'static Icon>,
    pub(super) chevron_nudge: f32,
    pub(super) chevron_rest: Color,
    pub(super) chevron_selected: Color,
    pub(super) guides_hover: Option<f32>,
}

impl TreeStyle {
    pub fn from_kit(k: &Kit) -> TreeStyle {
        TreeStyle {
            row_height: 24.0,
            indent: 14.0,
            padding: 6.0,
            guides: true,
            guide: k.c.border_muted,
            selected: k.alpha(k.c.text_accent, if k.dark { 0.24 } else { 0.2 }),
            hover: k.c.hover,
            gap: 4.0,
            radius: k.radius.sm,
            label: k.ty.ui,
            label_rest: k.c.text_base,
            label_selected: k.c.text_base,
            label_fade: None,
            chevron_only: false,
            chevron: None,
            chevron_nudge: 0.0,
            chevron_rest: k.c.icon_muted,
            chevron_selected: k.c.icon_muted,
            guides_hover: None,
        }
    }
    /// The overlay a row shows under the pointer (the theme's hover colour by default). A
    /// selected row keeps its selected fill instead.
    pub fn hover(mut self, c: Color) -> Self {
        self.hover = c;
        self
    }
    /// Space between the chevron, the icon and the label (4 points by default).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    /// The rows' corner radius (the theme's small radius by default).
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }
    /// The labels' font, and their colour at rest and on a selected row (the theme's UI font in
    /// its text colour by default). A [`super::TreeItem::label_color`] still wins.
    pub fn label(mut self, font: TextStyle, rest: Color, selected: Color) -> Self {
        (self.label, self.label_rest, self.label_selected) = (font, rest, selected);
        self
    }
    /// A label too long for its row fades out over its last `width` points instead of ending in
    /// an ellipsis.
    pub fn fade_long_labels(mut self, width: f32) -> Self {
        self.label_fade = Some(width.max(0.0));
        self
    }
    /// Folders show only their chevron, and a file's icon takes the chevron's place, as a file
    /// tree whose folders need no glyph of their own does. Off, every row keeps a chevron lane
    /// and folders show their folder icon ([`super::TreeItem::file`]).
    pub fn chevron_only_folders(mut self, on: bool) -> Self {
        self.chevron_only = on;
        self
    }
    /// The disclosure glyph, drawn as it is on an open folder and turned a quarter
    /// anticlockwise on a closed one (the theme's `chevron_down` by default).
    pub fn chevron(mut self, glyph: &'static Icon) -> Self {
        self.chevron = Some(glyph);
        self
    }
    /// The chevron's colour at rest and on a selected row (the theme's muted icon colour for both
    /// by default).
    pub fn chevron_colors(mut self, rest: Color, selected: Color) -> Self {
        (self.chevron_rest, self.chevron_selected) = (rest, selected);
        self
    }
    /// Moves the chevron down `dy` points, open or closed, to sit on the label's baseline.
    pub fn chevron_nudge(mut self, dy: f32) -> Self {
        self.chevron_nudge = dy;
        self
    }
    /// The indent guides hide until the pointer is over the tree, then show at `opacity`.
    pub fn guides_on_hover(mut self, opacity: f32) -> Self {
        self.guides_hover = Some(opacity.clamp(0.0, 1.0));
        self
    }
}
