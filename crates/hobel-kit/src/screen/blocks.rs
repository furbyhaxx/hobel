use hobel::{col, el, icon, row, text, Color, El, Icon};

use crate::{Acts, Button, ButtonVariant, ControlSize, Kit};

/// A titled part of a [`Screen`](crate::Screen), with an optional action such as "See all".
pub struct Section {
    title: String,
    action: Option<Button>,
    footnote: Option<String>,
    children: Vec<El>,
}

impl Section {
    /// Creates a section with a heading.
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), action: None, footnote: None, children: Vec::new() }
    }

    /// Adds a quiet text button at the heading's trailing end.
    pub fn action<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S) + 'static) -> Self {
        self.action =
            Some(Button::new(label).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Small).on_press(f));
        self
    }

    /// Adds explanatory text below the content.
    pub fn footnote(mut self, text: impl Into<String>) -> Self {
        self.footnote = crate::nonblank(text);
        self
    }

    /// Appends content.
    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    /// Builds the section.
    pub fn build(self, k: &Kit) -> El {
        let title = text(self.title).role("heading").font(k.ty.heading()).color(k.c.text_base).grow(1.0).wrap();
        let action = self.action.map(|b| {
            let slack = if touch(k) { 8.0 } else { 0.0 };
            b.build(k).h(28.0).hit_outset_sides(slack, slack, slack, slack)
        });
        col()
            .w_full()
            .gap(12.0)
            .child(row().w_full().min_h(28.0).gap(12.0).center_y().child(title).children(action))
            .children(self.children)
            .children(self.footnote.map(|s| text(s).font(k.ty.caption()).color(k.c.text_muted).w_full().wrap()))
    }
}

/// Rows on one raised card with hairlines between them: settings, search results, a day's entries.
/// Fill it with [`ListTile`](crate::ListTile)s.
pub struct ListGroup {
    rows: Vec<El>,
}

impl ListGroup {
    /// Creates an empty group.
    pub fn new() -> Self {
        Self { rows: Vec::new() }
    }

    /// Appends a row.
    pub fn row(mut self, row: El) -> Self {
        self.rows.push(row);
        self
    }

    /// Appends several rows. Use [`El::virtual_rows`] in a [`Screen::fixed`](crate::Screen::fixed)
    /// screen past a few hundred.
    pub fn rows(mut self, rows: impl IntoIterator<Item = El>) -> Self {
        self.rows.extend(rows);
        self
    }

    /// Builds the card.
    pub fn build(self, k: &Kit) -> El {
        let mut card = k.panel().padding(0.0).py(4.0);
        for (i, item) in self.rows.into_iter().enumerate() {
            if i > 0 {
                card = card
                    .child(row().w_full().px(16.0).child(el().w_full().h(1.0).fill(k.c.border_muted)).a11y_hidden());
            }
            card = card.child(item.w_full());
        }
        card
    }
}

impl Default for ListGroup {
    fn default() -> Self {
        Self::new()
    }
}

/// One number that matters, with its label and an optional icon and note.
pub struct StatTile {
    label: String,
    value: String,
    note: Option<(String, Option<Color>)>,
    icon: Option<&'static Icon>,
    acts: Acts,
}

impl StatTile {
    /// Creates a tile. `value` is already formatted: `"12 days"`, `"€ 1,240"`.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self { label: label.into(), value: value.into(), note: None, icon: None, acts: Acts::new() }
    }

    /// Adds a decorative icon.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Adds a small line under the value: `"3 more than last week"`.
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = crate::nonblank(note).map(|n| (n, None));
        self
    }

    /// [`Self::note`] in a state colour, such as `k.c.success.fg`.
    pub fn note_in(mut self, note: impl Into<String>, color: Color) -> Self {
        self.note = crate::nonblank(note).map(|n| (n, Some(color)));
        self
    }

    /// Makes the tile a button.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.acts.press(f);
        self
    }

    pub(super) fn value_width(&self, k: &Kit) -> f32 {
        hobel::text::measure(&self.value, &[], k.ty.title(), None).0.ceil()
    }

    /// Builds a single tile. For several, pass them to [`crate::Adaptive::tiles`] before building.
    pub fn build(self, k: &Kit) -> El {
        self.build_in(k, f32::INFINITY, 72.0)
    }

    pub(super) fn build_in(self, k: &Kit, width: f32, value_width: f32) -> El {
        let copy = col()
            .min_w(0.0)
            .gap(2.0)
            .child(text(self.value.clone()).font(k.ty.title()).color(k.c.text_base).w_full().wrap())
            .child(text(self.label.clone()).font(k.ty.small_medium).color(k.c.text_muted).w_full().wrap())
            .children(self.note.map(|(note, color)| {
                text(note).font(k.ty.caption()).color(color.unwrap_or(k.c.text_muted)).w_full().wrap()
            }));
        let icon = self.icon.map(|i| k.icon_badge(i));
        let content = if width < 32.0 + 40.0 + 12.0 + value_width {
            col().w_full().gap(12.0).children(icon).child(copy.w_full())
        } else {
            row().w_full().flex_wrap().gap(12.0).center_y().children(icon).child(copy.grow(1.0).min_w(72.0))
        };
        let tile = k.panel().child(content);
        if self.acts.is_empty() {
            tile
        } else {
            let label = format!("{}: {}", self.label, self.value);
            self.acts.apply(k.focus_ring(k.interactive(tile), 2.0, 2.0).role("button").label(label), true)
        }
    }
}

impl Kit {
    /// The raised card content sits on: full width, 16 pt padding, the kit's large corners, a
    /// hairline ring and a soft shadow. Add children, and make it pressable with
    /// [`Kit::interactive`].
    pub fn panel(&self) -> El {
        self.elevate(
            col().w_full().padding(16.0).radius(self.radius.lg).fill(self.c.surface_raised),
            &self.elevation.raised,
        )
    }

    /// An icon on a tinted rounded square, for leading a [`ListTile`](crate::ListTile) or a card.
    pub fn icon_badge(&self, glyph: &'static Icon) -> El {
        self.icon_badge_in(glyph, self.c.icon_accent)
    }

    /// [`Self::icon_badge`] in another colour, such as `k.c.warning.fg` or a category's own.
    pub fn icon_badge_in(&self, glyph: &'static Icon, color: Color) -> El {
        row()
            .size(40.0, 40.0)
            .center()
            .radius(self.radius.md)
            .fill(self.alpha(color, if self.dark { 0.18 } else { 0.12 }))
            .child(icon(glyph, 20.0).color(color))
            .a11y_hidden()
    }
}

impl Button {
    /// The screen's one main action, filled with the accent.
    pub fn primary(self) -> Self {
        self.variant(ButtonVariant::Submit)
    }

    /// A button with no surface until hovered, for secondary actions.
    pub fn quiet(self) -> Self {
        self.variant(ButtonVariant::GhostMuted)
    }

    /// Deletes or discards something.
    pub fn destructive(self) -> Self {
        self.variant(ButtonVariant::Danger)
    }
}

pub(super) fn touch(k: &Kit) -> bool {
    crate::mobile::touch_metrics(k)
}
