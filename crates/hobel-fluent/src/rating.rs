//! Fluent star ratings backed by Hobel Kit input and accessibility.

use hobel::{Anim, Color, El, Tx, el, icon, row, text};
use hobel_kit::glyphs;
use hobel_kit::headless::{Rating, RatingFill, RatingMark};

pub use hobel_kit::headless::{RatingMode, RatingPrecision, RatingState};

use crate::FluentTheme;

/// A star rating with an explicit committed value next to the stars.
pub struct RatingControl<'a> {
    rating: Rating<'a>,
    state: &'a RatingState,
    mode: RatingMode,
}

impl<'a> RatingControl<'a> {
    pub fn new(key: impl Into<String>, label: impl Into<String>, state: &'a RatingState) -> Self {
        Self {
            rating: Rating::new(key, label, state),
            state,
            mode: RatingMode::Editable,
        }
    }

    pub fn mode(mut self, mode: RatingMode) -> Self {
        self.mode = mode;
        self.rating = self.rating.mode(mode);
        self
    }

    /// Let users remove a rating with Delete, Backspace, or a second press on their score.
    pub fn allow_clear(mut self, enabled: bool) -> Self {
        self.rating = self.rating.allow_clear(enabled);
        self
    }

    /// Supply a localized spoken value for screen readers.
    pub fn value_text(mut self, value: impl Into<String>) -> Self {
        self.rating = self.rating.value_text(value);
        self
    }

    pub fn build<S: 'static>(
        self,
        theme: &FluentTheme,
        lens: impl for<'s> Fn(&'s mut S) -> &'s mut RatingState + 'static,
    ) -> El {
        self.build_on_change(theme, lens, |_, _, _| {})
    }

    /// Report changes to the committed score, including clearing, to the application.
    pub fn build_on_change<S: 'static>(
        self,
        theme: &FluentTheme,
        lens: impl for<'s> Fn(&'s mut S) -> &'s mut RatingState + 'static,
        on_change: impl Fn(&mut S, Option<f32>, &mut Tx) + 'static,
    ) -> El {
        let editable = self.mode == RatingMode::Editable;
        let display = self.mode == RatingMode::ReadOnly;
        let target = if display { 24.0 } else { 32.0 };
        let size = if display { 16.0 } else { 20.0 };
        let mut stars = row().radius(4.0);
        if editable {
            stars = stars.focus_ring(2.0, 0.0, theme.focus());
        }
        stars = self.rating.build(
            stars,
            target,
            |mark| star(mark, size, theme),
            |target| {
                let target = target
                    .radius(4.0)
                    .press_motion(Anim::INSTANT, Anim::INSTANT);
                if theme.forced_colors() {
                    target
                        .border(1.0, Color::TRANSPARENT)
                        .press_border(theme.focus())
                } else {
                    target.press_fill(theme.pressed)
                }
            },
            lens,
            on_change,
        );

        let score = self.state.value().map_or_else(
            || "No rating".to_owned(),
            |n| format!("{n} / {}", self.state.maximum()),
        );
        let ink = if self.mode == RatingMode::Disabled {
            theme.disabled_text()
        } else {
            theme.text()
        };
        row()
            .min_w(0.0)
            .gap(8.0)
            .center_y()
            .flex_wrap()
            .child(stars)
            .child(
                text(score)
                    .font(FluentTheme::BODY)
                    .color(ink)
                    .text_byte_order(true)
                    .a11y_hidden(),
            )
    }
}

fn star(mark: RatingMark, size: f32, theme: &FluentTheme) -> El {
    let outline = if mark.mode == RatingMode::Disabled {
        theme.disabled_text()
    } else {
        theme.secondary_text()
    };
    let solid = match mark.mode {
        RatingMode::Disabled => outline,
        _ if mark.preview && !theme.forced_colors() => theme.accent_hover,
        _ => theme.accent(),
    };
    let empty = || icon(&glyphs::STAR, size).color(outline);
    let filled = || icon(&glyphs::STAR_FILLED, size).color(solid);
    match mark.fill {
        RatingFill::Empty => empty(),
        RatingFill::Full => filled(),
        RatingFill::Half => el().size(size, size).child(empty()).child(
            el().size(size * 0.5, size)
                .absolute(0.0, 0.0)
                .clip_rounded(0.0)
                .child(filled().absolute(0.0, 0.0)),
        ),
    }
}
