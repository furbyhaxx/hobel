//! Drive Fluent ratings through the shared pointer, keyboard and accessibility routes.

use hobel::accesskit::{Action, ActionData, Role, Toggled};
use hobel::{
    Color, Cx, Direction, El, Env, Key, KeyEvent, Runtime, SystemContrast, TouchPhase, col,
};
use hobel_fluent::controls::{RadioGroup, RadioItem};
use hobel_fluent::{FluentTheme, RatingControl, RatingMode, RatingPrecision, RatingState, Switch};

struct State {
    rating: RatingState,
    changes: Vec<Option<f32>>,
    direction: Direction,
    mode: RatingMode,
    allow_clear: bool,
    switch: bool,
    radio: bool,
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let theme = FluentTheme::for_window(cx);
    let kit = theme.kit(cx.system_dark());
    col()
        .w_full()
        .h_full()
        .padding(12.0)
        .gap(12.0)
        .items_start()
        .fill(theme.canvas())
        .child(
            RatingControl::new("rating", "Route rating", &s.rating)
                .mode(s.mode)
                .allow_clear(s.allow_clear)
                .build_on_change(
                    &theme,
                    |s: &mut State| &mut s.rating,
                    |s, value, _| s.changes.push(value),
                )
                .dir(s.direction),
        )
        .child(
            Switch::new("switch", "Show ratings", s.switch)
                .build(&theme, |s: &mut State, yes, _| s.switch = yes),
        )
        .child(
            RadioGroup::new()
                .label("Sort")
                .item(
                    RadioItem::new("By date", !s.radio).on_select(|s: &mut State| s.radio = false),
                )
                .item(RadioItem::new("By name", s.radio).on_select(|s: &mut State| s.radio = true))
                .build(&kit),
        )
}

fn mount(
    rating: RatingState,
    mode: RatingMode,
    direction: Direction,
    allow_clear: bool,
) -> Runtime<State> {
    let state = State {
        rating,
        changes: Vec::new(),
        direction,
        mode,
        allow_clear,
        switch: false,
        radio: false,
    };
    let mut rt = Runtime::new(state, view, (420.0, 300.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn rect(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}

fn hover(rt: &mut Runtime<State>, key: &str) {
    let [x, y, w, h] = rect(rt, key);
    rt.pointer_move(x + w * 0.5, y + h * 0.5);
    rt.frame(0.016);
}

fn click(rt: &mut Runtime<State>, key: &str) {
    hover(rt, key);
    let [x, y, w, h] = rect(rt, key);
    let (x, y) = (x + w * 0.5, y + h * 0.5);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Default::default(),
    });
    rt.frame(0.016);
}

#[test]
fn hovering_three_stars_leaves_the_score_empty_until_click() {
    let mut rt = mount(
        RatingState::new(5, RatingPrecision::Whole, None),
        RatingMode::Editable,
        Direction::Ltr,
        true,
    );
    hover(&mut rt, "rating-choice-3");
    assert_eq!(rt.state.rating.preview(), Some(3.0));
    assert_eq!(rt.state.rating.value(), None);
    assert!(rt.state.changes.is_empty());
    let tree = rt.accessibility_tree();
    let (_, rating) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("rating"))
        .unwrap_or_else(|| panic!("missing rating slider"));
    assert_eq!(rating.role(), Role::Slider);
    assert_eq!(rating.numeric_value(), Some(0.0));
    assert_eq!(rating.value(), Some("No rating, out of 5"));
    assert!(!tree.nodes.iter().any(|(_, n)| {
        n.author_id()
            .is_some_and(|key| key.starts_with("rating-choice-"))
    }));

    hover(&mut rt, "rating-choice-4");
    assert_eq!(rt.state.rating.preview(), Some(4.0));
    rt.pointer_move(400.0, 270.0);
    rt.frame(0.016);
    assert_eq!(rt.state.rating.preview(), None);
    click(&mut rt, "rating-choice-3");
    assert_eq!(rt.state.changes, [Some(3.0)]);
    let tree = rt.accessibility_tree();
    let (_, rating) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("rating"))
        .unwrap_or_else(|| panic!("missing rating slider"));
    assert_eq!(rating.value(), Some("3 of 5"));
    assert_eq!(rating.numeric_value(), Some(3.0));
    assert!(
        rt.elements()
            .iter()
            .any(|el| el.focused && el.key.as_deref() == Some("rating"))
    );
    key(&mut rt, Key::Right);
    key(&mut rt, Key::Delete);
    assert_eq!(rt.state.changes, [Some(3.0), Some(4.0), None]);
    click(&mut rt, "rating-choice-2");
    click(&mut rt, "rating-choice-2");
    assert_eq!(rt.state.rating.value(), None);
    assert_eq!(&rt.state.changes[3..], [Some(2.0), None]);
}

#[test]
fn half_ratings_support_rtl_pointer_and_keyboard_and_assistive_stepping() {
    let mut rt = mount(
        RatingState::new(7, RatingPrecision::Half, None),
        RatingMode::Editable,
        Direction::Rtl,
        false,
    );
    assert!(rect(&rt, "rating-choice-1")[0] > rect(&rt, "rating-choice-2")[0]);
    assert!(rect(&rt, "rating-choice-2")[0] > rect(&rt, "rating-choice-3")[0]);
    click(&mut rt, "rating-choice-5");
    assert_eq!(rt.state.rating.value(), Some(2.5));
    key(&mut rt, Key::Left);
    assert_eq!(rt.state.rating.value(), Some(3.0));
    key(&mut rt, Key::Right);
    assert_eq!(rt.state.rating.value(), Some(2.5));
    key(&mut rt, Key::Delete);
    assert_eq!(rt.state.rating.value(), Some(2.5));
    let tree = rt.accessibility_tree();
    let (_, slider) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("rating"))
        .unwrap_or_else(|| panic!("missing rating slider"));
    assert_eq!(slider.numeric_value_step(), Some(0.5));
    assert_eq!(slider.value(), Some("2.5 of 7"));
    assert!(rt.accessibility_action(
        "rating",
        Action::SetValue,
        Some(ActionData::NumericValue(80.0))
    ));
    rt.frame(0.016);
    assert_eq!(rt.state.rating.value(), Some(7.0));
    assert!(rt.accessibility_action("rating", Action::Decrement, None));
    rt.frame(0.016);
    assert_eq!(rt.state.rating.value(), Some(6.5));
    key(&mut rt, Key::Home);
    assert_eq!(rt.state.rating.value(), Some(0.5));
}

#[test]
fn read_only_and_disabled_ratings_remain_visible_and_skip_focus() {
    for mode in [RatingMode::ReadOnly, RatingMode::Disabled] {
        let mut rt = mount(
            RatingState::new(5, RatingPrecision::Half, Some(3.5)),
            mode,
            Direction::Ltr,
            true,
        );
        click(&mut rt, "rating-star-5");
        assert_eq!(rt.state.rating.value(), Some(3.5));
        assert_eq!(rt.state.rating.preview(), None);
        assert!(rt.state.changes.is_empty());
        key(&mut rt, Key::Tab);
        assert!(
            rt.elements()
                .iter()
                .any(|el| el.focused && el.key.as_deref() == Some("switch"))
        );
        assert!(!rt.accessibility_action("rating", Action::Increment, None));
        let tree = rt.accessibility_tree();
        let (_, rating) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.author_id() == Some("rating"))
            .unwrap_or_else(|| panic!("missing readout"));
        if mode == RatingMode::ReadOnly {
            assert_eq!(rating.role(), Role::Image);
            assert_eq!(rating.label(), Some("Route rating, 3.5 of 5"));
        } else {
            assert!(rating.is_disabled());
            assert_eq!(rating.value(), Some("3.5 of 5"));
        }
    }
}

#[test]
fn touch_commits_on_release_and_ignores_a_cancelled_tap() {
    let mut rt = mount(
        RatingState::new(5, RatingPrecision::Whole, None),
        RatingMode::Editable,
        Direction::Ltr,
        true,
    );
    let [x, y, w, h] = rect(&rt, "rating-choice-4");
    let (x, y) = (x + w * 0.5, y + h * 0.5);
    rt.touch(1, TouchPhase::Started, x, y, 0.10);
    rt.touch(1, TouchPhase::Cancelled, x, y, 0.15);
    rt.frame(0.16);
    assert!(rt.state.changes.is_empty());
    rt.touch(2, TouchPhase::Started, x, y, 0.20);
    rt.touch(2, TouchPhase::Ended, x, y, 0.25);
    rt.frame(0.26);
    assert_eq!(rt.state.changes, [Some(4.0)]);
}

#[test]
fn system_contrast_keeps_rating_switch_and_radio_operable() {
    let mut rt = mount(
        RatingState::new(5, RatingPrecision::Whole, Some(1.0)),
        RatingMode::Editable,
        Direction::Ltr,
        true,
    );
    rt.set_system_contrast(Some(SystemContrast {
        window: Color::BLACK,
        text: Color::WHITE,
        highlight: Color {
            r: 0.0,
            ..Color::WHITE
        },
        highlight_text: Color::BLACK,
        disabled: Color::WHITE.mix(Color::BLACK, 0.5),
        button: Color::BLACK,
        button_text: Color::WHITE,
        link: Color {
            b: 0.0,
            ..Color::WHITE
        },
    }));
    rt.frame(0.016);
    click(&mut rt, "rating-choice-3");
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Text(" ".into()));
    click(&mut rt, "item1");
    assert_eq!(rt.state.rating.value(), Some(3.0));
    assert!(rt.state.switch);
    assert!(rt.state.radio);
    let tree = rt.accessibility_tree();
    for name in ["Show ratings", "By name"] {
        let (_, selected) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(name))
            .unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(selected.toggled(), Some(Toggled::True));
    }
}
