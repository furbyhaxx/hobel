//! Route feedback in the selection and range exhibit.

use hobel::{Direction, El, col, row, text};
use hobel_fluent::{FluentTheme, RatingControl, RatingMode, RatingPrecision, RatingState, Switch};

use super::{State, card};

pub(super) struct Showcase {
    score: RatingState,
    group: RatingState,
    archived: RatingState,
    rtl: bool,
}

impl Default for Showcase {
    fn default() -> Self {
        Self {
            score: RatingState::new(5, RatingPrecision::Whole, None),
            group: RatingState::new(5, RatingPrecision::Half, Some(4.5)),
            archived: RatingState::new(5, RatingPrecision::Whole, Some(2.0)),
            rtl: false,
        }
    }
}

impl Showcase {
    pub(super) fn dismiss(&mut self) {
        self.score.clear_preview();
    }
}

pub(super) fn view(s: &State, theme: &FluentTheme) -> El {
    let state = &s.catalog.rating;
    let personal = RatingControl::new("route-rating", "Your route rating", &state.score)
        .allow_clear(true)
        .build(theme, |s: &mut State| &mut s.catalog.rating.score);
    let group = RatingControl::new("group-rating", "Group average", &state.group)
        .mode(RatingMode::ReadOnly)
        .build(theme, |s: &mut State| &mut s.catalog.rating.group);
    let archived = RatingControl::new("archived-rating", "Archived route rating", &state.archived)
        .mode(RatingMode::Disabled)
        .build(theme, |s: &mut State| &mut s.catalog.rating.archived);
    let direction = if state.rtl {
        Direction::Rtl
    } else {
        Direction::Ltr
    };
    let heading = |label: &str| {
        text(label)
            .font(FluentTheme::BODY)
            .color(theme.text())
            .a11y_hidden()
    };
    let sample = |title, rating| {
        col()
            .min_w(0.0)
            .gap(4.0)
            .child(heading(title))
            .child(rating)
    };
    let layout = row()
        .w_full()
        .gap(24.0)
        .flex_wrap()
        .child(sample("Your rating", personal))
        .child(sample("Group average", group))
        .child(sample("Archived entry", archived))
        .dir(direction);
    let direction_switch = Switch::new("rating-rtl", "Right-to-left ratings", state.rtl).build(
        theme,
        |s: &mut State, yes, _| {
            s.catalog.rating.dismiss();
            s.catalog.rating.rtl = yes;
        },
    );
    card("Route feedback", theme).child(layout).child(
        row()
            .center_y()
            .gap(10.0)
            .child(direction_switch)
            .child(heading("Right-to-left ratings")),
    )
}
