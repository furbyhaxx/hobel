use hobel::{col, el, icon, oklch, row, text, Align, Color, Current, Cursor, El, Icon, Pixels, SurfaceFit, TextStyle, Tx};

use unicode_segmentation::UnicodeSegmentation;

use super::touch_metrics;
use crate::tokens::palette::readable;
use crate::{Acts, Button, ButtonVariant, Kit};

/// A list row with leading artwork, text, and a trailing accessory.
pub struct ListTile {
    title: String,
    subtitle: Option<String>,
    leading: Option<El>,
    control: Option<El>,
    trailing: Option<El>,
    divider: bool,
    selected: bool,
    wrap: bool,
    acts: Acts,
}

impl ListTile {
    /// Creates a non-interactive tile with a title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            leading: None,
            control: None,
            trailing: None,
            divider: false,
            selected: false,
            wrap: false,
            acts: Acts::new(),
        }
    }

    /// Shows a line of secondary text below the title.
    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        self.subtitle = crate::nonblank(text);
        self
    }

    /// Places non-interactive artwork or an avatar before the title.
    pub fn leading(mut self, content: El) -> Self {
        self.leading = Some(content);
        self
    }

    /// Places a checkbox or radio button first in the row, with its own focus and press. The rest
    /// of the tile keeps [`Self::on_press`], so one row can be ticked off and opened.
    pub fn control(mut self, content: El) -> Self {
        self.control = Some(content);
        self
    }

    /// Places an accessory after the title. An interactive accessory has its own focus and press.
    pub fn trailing(mut self, content: El) -> Self {
        self.trailing = Some(content);
        self
    }

    /// Shows a subtle inset hairline separator below the tile.
    pub fn divider(mut self, show: bool) -> Self {
        self.divider = show;
        self
    }

    /// Marks the tile whose content is on screen beside the list.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Gives the title and subtitle the lines they need instead of cutting them at one. Large
    /// system text always wraps.
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    /// Makes the tile's artwork and text a single labelled button.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.acts.press(f);
        self
    }

    /// Like [`Self::on_press`], with access to the transaction.
    pub fn on_press_tx<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }

    /// Builds the tile. Touch metrics make it at least 48 pt tall (56 pt with a subtitle).
    pub fn build(self, k: &Kit) -> El {
        let height = match (touch_metrics(k), self.subtitle.is_some()) {
            (true, true) => 56.0,
            (true, false) => 48.0,
            (false, true) => 48.0,
            (false, false) => 40.0,
        };
        let title_size = k.ty.body.size.max(15.0);
        let title_font = TextStyle { size: title_size, weight: 500.0, line_height: title_size + 5.0, ..k.ty.body_medium };
        let subtitle_size = k.ty.small.size.max(13.0);
        let subtitle_font = TextStyle { size: subtitle_size, weight: 400.0, line_height: (subtitle_size * 1.38).round(), ..k.ty.ui };
        let fill = if self.selected { k.c.pressed } else { Color::TRANSPARENT };
        let ink = |on: Color| {
            if self.selected && k.forced.is_none() {
                readable(crate::over(fill, k.c.layer_01), on, 4.6)
            } else {
                on
            }
        };
        let line = |s: &str, font: TextStyle, color: Color| {
            let line = text(s.to_owned()).w_full().font(font).color(color);
            if self.wrap || title_size > 20.0 { line.wrap() } else { line.truncate() }
        };
        let title_ink = if self.selected { k.c.text_accent } else { k.c.text_base };
        let mut copy = col().grow(1.0).shrink().min_w(0.0).gap(2.0).child(line(&self.title, title_font, ink(title_ink)));
        if let Some(subtitle) = &self.subtitle {
            copy = copy.child(line(subtitle, subtitle_font, ink(k.c.text_muted)));
        }
        let mut primary = row()
            .min_h(height)
            .min_w(0.0)
            .shrink()
            .pl(if self.control.is_some() { 4.0 } else { 16.0 })
            .pr(16.0)
            .py(6.0)
            .radius(12.0)
            .center_y()
            .gap(12.0)
            .children(self.leading)
            .child(copy);
        if !self.acts.is_empty() {
            primary = self.acts.apply(
                k.focus_ring(k.interactive(primary), 2.0, -2.0)
                    .role("button")
                    .label(self.title)
                    .description(self.subtitle.unwrap_or_default())
                    .min_w(44.0)
                    .cursor(Cursor::Pointer),
                true,
            );
            if self.selected {
                primary = primary.current(Current::True);
            }
        }
        let content = if self.trailing.is_some() || self.control.is_some() {
            // Both sides leave a small control room for its 44 pt hit area.
            let gap = if touch_metrics(k) { 13.0 } else { 8.0 };
            row()
                .w_full()
                .center_y()
                .children(self.control.map(|control| row().pl(16.0).pr(13.0).child(control)))
                .child(primary.grow(1.0).key("tile-primary"))
                .children(self.trailing.map(|trailing| row().pl(gap).pr(16.0).child(trailing)))
        } else {
            primary.w_full()
        };
        let content = if self.selected { content.radius(12.0).fill(fill) } else { content };
        if self.divider {
            col()
                .w_full()
                .child(content)
                .child(row().w_full().px(16.0).child(el().w_full().h(0.5).fill(k.c.border_muted).a11y_hidden()))
        } else {
            content
        }
    }
}

/// A labelled image, glyph, or initials at a consistent avatar size.
pub struct Avatar {
    label: String,
    initials: String,
    image: Option<Pixels>,
    icon: Option<&'static Icon>,
    size: f32,
    squircle: bool,
    fallback: Option<&'static Icon>,
    colors: Option<(Color, Color)>,
}

impl Avatar {
    /// Creates a medium avatar. The label supplies the initials unless overridden.
    pub fn new(label: impl Into<String>) -> Self {
        let label = label.into();
        let mut words = label.split_whitespace();
        let initial = |word: &str| word.graphemes(true).next().map(str::to_uppercase);
        let first = words.next().and_then(initial);
        let last = words.last().and_then(initial);
        let initials = first.into_iter().chain(last).collect();
        Self { label, initials, image: None, icon: None, size: 40.0, squircle: false, fallback: None, colors: None }
    }

    /// Replaces the generated initials.
    pub fn initials(mut self, value: impl Into<String>) -> Self {
        self.initials = value.into();
        self
    }

    /// Crops a photo to the avatar's shape, over the fallback while the pixels are loading.
    pub fn image(mut self, pixels: &Pixels) -> Self {
        self.image = Some(pixels.clone());
        self
    }

    /// Uses a glyph instead of initials when there is no photo.
    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Uses a glyph only when there are no initials or photo.
    pub fn fallback_icon(mut self, glyph: &'static Icon) -> Self {
        self.fallback = Some(glyph);
        self
    }

    /// Sets the fallback colors, for example from the user's forced-colors palette.
    pub fn colors(mut self, fill: Color, ink: Color) -> Self {
        self.colors = Some((fill, ink));
        self
    }

    /// Uses a 28 pt avatar.
    pub fn sm(self) -> Self {
        self.size(28.0)
    }

    /// Uses the default 40 pt avatar.
    pub fn md(self) -> Self {
        self.size(40.0)
    }

    /// Uses a 56 pt avatar.
    pub fn lg(self) -> Self {
        self.size(56.0)
    }

    /// Uses a custom square size in points. Keeps the previous size on invalid input.
    pub fn size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.size = size;
        }
        self
    }

    /// Uses continuous corners rather than a circle.
    pub fn squircle(mut self) -> Self {
        self.squircle = true;
        self
    }

    /// Builds an image role named by the label; a blank label makes the avatar decorative.
    pub fn build(self, k: &Kit) -> El {
        let size = self.size;
        let radius = if self.squircle { k.radius.xl.min(size / 2.0) } else { size / 2.0 };
        let (fill, ink) = self.colors.unwrap_or_else(|| {
            let hash = self.label.bytes().fold(2166136261u32, |a, byte| (a ^ u32::from(byte)).wrapping_mul(16777619));
            let tinted = oklch(if k.dark { 0.38 } else { 0.83 }, 0.11, (hash % 360) as f32);
            (k.c.layer_02.mix(tinted, 0.35), k.c.text_base)
        });
        let glyph = self.icon.or_else(|| if self.initials.trim().is_empty() { self.fallback } else { None });
        let mark = match glyph {
            Some(glyph) => icon(glyph, size * 0.45).color(self.colors.map_or(k.c.icon_base, |(_, ink)| ink)),
            None => text(self.initials)
                .font(hobel::TextStyle { size: (size * 0.34).min(24.0), ..k.ty.ui_medium })
                .color(ink)
                .truncate()
                .max_w((size - 4.0).max(0.0)),
        };
        let mut avatar = col().size(size, size).center().radius(radius).fill(fill).child(mark.a11y_hidden());
        if self.squircle {
            avatar = avatar.continuous_corners();
        }
        if let Some(image) = self.image {
            let photo = el()
                .absolute(0.0, 0.0)
                .size(size, size)
                .radius(radius)
                .pixels_fit(&image, SurfaceFit::Fill)
                .a11y_hidden();
            avatar = avatar.child(if self.squircle { photo.continuous_corners() } else { photo });
        }
        match crate::nonblank(self.label) {
            Some(label) => avatar.role("img").label(label),
            None => avatar.a11y_hidden(),
        }
    }
}

/// The role and styling of a [`Chip`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChipVariant {
    /// A toggle that may be selected.
    Filter,
    /// A shortcut that performs an action.
    #[default]
    Assist,
    /// A token, optionally removable with a separate dismiss action.
    Input,
}

/// A pill with optional icon, selection, and a separately focusable dismiss button.
pub struct Chip {
    label: String,
    variant: ChipVariant,
    icon: Option<&'static Icon>,
    selected: bool,
    press: Acts,
    dismiss: Option<(String, Acts)>,
}

impl Chip {
    /// Creates an assist chip with a visible label.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            variant: ChipVariant::Assist,
            icon: None,
            selected: false,
            press: Acts::new(),
            dismiss: None,
        }
    }

    /// Sets the chip's variant.
    pub fn variant(mut self, variant: ChipVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Places an icon before the label.
    pub fn icon(mut self, image: &'static Icon) -> Self {
        self.icon = Some(image);
        self
    }

    /// Draws the selected style. A filter button exposes it as the pressed state.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Runs when the chip's primary area is activated.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.press.press(f);
        self
    }

    /// Adds a separate dismiss button with an app-supplied accessible name.
    pub fn on_dismiss<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S) + 'static) -> Self {
        let mut acts = Acts::new();
        acts.press(f);
        self.dismiss = Some((label.into(), acts));
        self
    }

    /// Builds the pill with touch targets when the kit has touch metrics.
    pub fn build(self, k: &Kit) -> El {
        let height = if touch_metrics(k) { 44.0 } else { 30.0 };
        let radius = 999.0;
        let fill = if self.selected { k.c.bg_accent.alpha(if k.dark { 0.20 } else { 0.16 }) } else { k.c.layer_02 };
        let ink = if self.selected { super::accent_text(k, fill, k.c.bg_base) } else { k.c.text_base };
        let glyph =
            self.icon.or_else(|| (self.selected && self.variant == ChipVariant::Filter).then_some(k.glyph.check));
        let mut primary = row()
            .min_h(height)
            .min_w(height)
            .center()
            .gap(6.0)
            .px(14.0)
            .radius(radius)
            .children(glyph.map(|i| icon(i, 16.0).color(ink).a11y_hidden()))
            .child(text(self.label.clone()).font(k.ty.ui_medium).color(ink));
        if !self.press.is_empty() {
            primary = k
                .focus_ring(k.interactive(primary), 2.0, -2.0)
                .role("button")
                .label(self.label)
                .cursor(Cursor::Pointer);
            if self.variant == ChipVariant::Filter {
                primary = primary.checked(self.selected);
            }
            primary = self.press.apply(primary, true);
        }
        let Some((label, dismiss)) = self.dismiss else {
            return primary.fill(fill);
        };
        let button = row()
            .key("chip-dismiss")
            .size(height, height)
            .center()
            .radius(radius)
            .role("button")
            .label(label)
            .cursor(Cursor::Pointer)
            .child(icon(k.glyph.close, 16.0).color(ink).a11y_hidden());
        row()
            .radius(radius)
            .fill(fill)
            .center_y()
            .child(primary.key("chip-primary"))
            .child(dismiss.apply(k.focus_ring(k.interactive(button), 2.0, -2.0), true))
    }
}

/// An elevated primary action. Use it alone or put it in a [`crate::Scaffold`].
pub struct FloatingActionButton {
    icon: &'static Icon,
    label: String,
    extended: bool,
    acts: Acts,
}

impl FloatingActionButton {
    /// Creates an icon button with an accessible name.
    pub fn new(icon: &'static Icon, label: impl Into<String>) -> Self {
        Self::with_acts(icon, label, Acts::new())
    }

    pub(crate) fn with_acts(icon: &'static Icon, label: impl Into<String>, acts: Acts) -> Self {
        Self { icon, label: label.into(), extended: false, acts }
    }

    /// Shows the label next to the icon.
    pub fn extended(mut self) -> Self {
        self.extended = true;
        self
    }

    /// Runs when the action is activated by touch, a pointer, or the keyboard.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.acts.press(f);
        self
    }

    /// Like [`Self::on_press`], with access to the transaction.
    pub fn on_press_tx<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }

    /// Builds a button at least 56 points wide and tall.
    pub fn build(self, k: &Kit) -> El {
        let h = 56.0;
        let mut button = row()
            .min_w(h)
            .min_h(h)
            .center()
            .gap(8.0)
            .role("button")
            .label(self.label.clone())
            .radius(999.0)
            .fill(k.c.bg_accent)
            .child(icon(self.icon, 22.0).color(k.c.submit_icon).a11y_hidden());
        if self.extended {
            button = button.px(20.0).child(text(self.label).font(k.ty.ui_medium).color(k.c.submit_fg).a11y_hidden());
        }
        let button = k.elevate(button, &k.elevation.floating);
        if self.acts.is_empty() {
            button.disabled(true)
        } else {
            let button = k.interactive_with(button, k.c.submit_hover, k.c.contrast_pressed);
            self.acts.apply(k.focus_ring(button.cursor(Cursor::Pointer), 2.0, 2.0), true)
        }
    }
}

/// A full-pill primary action button that displays fractional completion across its surface.
///
/// Useful for media playback resume/pause buttons (for example `"Resume · 32 min left"`) or
/// download/upload actions where the button itself communicates progress.
pub struct ProgressButton {
    label: String,
    icon: Option<&'static Icon>,
    progress: f32,
    tint: Option<Color>,
    acts: Acts,
}

impl ProgressButton {
    /// Creates a progress pill button with a visible label and accessible name.
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), icon: None, progress: 0.0, tint: None, acts: Acts::new() }
    }

    /// Places a leading icon next to the centered label.
    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Sets the completion fraction in `0.0..=1.0`. Values outside the range are clamped;
    /// non-finite values resolve to `0.0`.
    pub fn progress(mut self, fraction: f32) -> Self {
        self.progress = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 };
        self
    }

    /// Overrides the accent tint (defaults to [`crate::Palette::bg_accent`]).
    pub fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }

    /// Runs when the button is activated by touch, pointer, or keyboard.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.acts.press(f);
        self
    }

    /// Like [`Self::on_press`], with access to the transaction.
    pub fn on_press_tx<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }

    /// Builds a full-pill progress button (`min_h` 52 pt on touch, 48 pt on desktop).
    pub fn build(self, k: &Kit) -> El {
        let h = if touch_metrics(k) { 52.0 } else { 48.0 };
        let accent = self.tint.unwrap_or(k.c.bg_accent);
        let track_fill = super::scale_alpha(accent, if k.dark { 0.80 } else { 0.84 });
        let fill_shade = k.c.black.alpha(if k.dark { 0.24 } else { 0.22 });
        let ink = super::ink_on_accent(k, accent);
        let font = TextStyle { size: 15.0, weight: 600.0, line_height: 20.0, ..k.ty.body_medium };
        let progress_bar = (self.progress > 0.0).then(|| {
            let mut bar = el()
                .key("progress-button-fill")
                .pin(Some(0.0), Some(0.0), None, Some(0.0))
                .w_frac(self.progress)
                .fill(fill_shade)
                .a11y_hidden();
            if cfg!(target_os = "android") {
                bar = bar.corners([999.0, 0.0, 0.0, 999.0]);
            }
            bar
        });
        let content = row()
            .w_full()
            .min_h(h)
            .px(20.0)
            .center()
            .gap(8.0)
            .children(self.icon.map(|glyph| icon(glyph, 18.0).color(ink).a11y_hidden()))
            .child(text(self.label.clone()).font(font).color(ink).truncate().a11y_hidden());
        let mut button = row()
            .w_full()
            .min_h(h)
            .min_w(h)
            .radius(999.0)
            .continuous_corners()
            .fill(track_fill)
            .role("button")
            .label(self.label)
            .children(progress_bar)
            .child(content);
        if !cfg!(target_os = "android") {
            button = button.clip_rounded(999.0);
        }
        let button = k.elevate(button, &k.elevation.raised);
        if self.acts.is_empty() {
            button.disabled(true)
        } else {
            let button = k.interactive_with(button, k.c.submit_hover, k.c.contrast_pressed);
            self.acts.apply(k.focus_ring(button.cursor(Cursor::Pointer), 2.0, 2.0), true)
        }
    }
}

/// A centered placeholder for content that is empty, unavailable, or offline.
pub struct EmptyState {
    title: String,
    description: Option<String>,
    icon: Option<&'static Icon>,
    action: Option<Button>,
}

impl EmptyState {
    /// Creates a placeholder with a title.
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), description: None, icon: None, action: None }
    }

    /// Explains why content is missing and what to do next.
    pub fn description(mut self, value: impl Into<String>) -> Self {
        self.description = crate::nonblank(value);
        self
    }

    /// Adds a decorative illustration glyph.
    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Adds the primary action, such as Retry or Add Account.
    pub fn action<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S) + 'static) -> Self {
        self.action = Some(Button::new(label).variant(ButtonVariant::Submit).on_press(f));
        self
    }

    /// Builds a placeholder centered in the space given to it.
    pub fn build(self, k: &Kit) -> El {
        let title_font = TextStyle { size: 17.0, weight: 600.0, line_height: 22.0, ..k.ty.body_medium };
        col().w_full().min_h(0.0).center().padding(24.0).child(
            col()
                .w_full()
                .max_w(280.0)
                .center()
                .gap(12.0)
                .children(self.icon.map(|glyph| {
                    row()
                        .size(56.0, 56.0)
                        .center()
                        .radius(999.0)
                        .fill(k.c.layer_02)
                        .a11y_hidden()
                        .child(icon(glyph, 24.0).color(k.c.icon_muted).a11y_hidden())
                }))
                .child(
                    text(self.title)
                        .w_full()
                        .wrap()
                        .align(Align::Center)
                        .role("heading")
                        .font(title_font)
                        .color(k.c.text_base),
                )
                .children(
                    self.description.map(|copy| {
                        text(copy).w_full().wrap().align(Align::Center).font(k.ty.ui).color(k.c.text_muted)
                    }),
                )
                .children(self.action.map(|button| button.build(k).min_w(44.0).mt(4.0))),
        )
    }
}
