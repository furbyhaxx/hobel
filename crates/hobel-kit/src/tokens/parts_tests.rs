use std::collections::HashSet;
use std::fmt::Debug;
use std::hash::Hash;

use hobel::test::TestApp;
use hobel::{Color, Cx, El, ScrollSpec, Side, TextEdit, col, el, row};

use super::*;
use crate::shell::{TabItem, TabOrientation};
use crate::{
    Button, Combobox, ComboboxEvent, ComboboxOption, ComboboxState, IconButton, PopupItem, PopupList, Select, State,
    TabStrip, TextArea, TextInput, root,
};

const REST: Color = Color { r: 0.2, g: 0.3, b: 0.4, a: 1.0 };
const LOCAL: Color = Color { r: 0.35, g: 0.2, b: 0.65, a: 1.0 };
const HOVER: Color = Color { r: 0.5, g: 0.25, b: 0.1, a: 1.0 };
const FOCUS: Color = Color { r: 0.15, g: 0.55, b: 0.35, a: 1.0 };
const INK: Color = Color { r: 0.8, g: 0.9, b: 0.15, a: 1.0 };

#[test]
fn quarter_points_round_clamp_and_saturate() {
    for (input, output) in [
        (-1.0, 0.0), (f32::NAN, 0.0), (1.12, 1.0), (1.125, 1.25),
        (2.875, 3.0), (20_000.0, 16_383.75), (f32::INFINITY, 16_383.75),
    ] {
        assert_eq!(QuarterPt::new(input).to_f32(), output);
    }
}

fn memo_keys<T: Copy + Debug + Eq + Hash>(a: T, equivalent: T, changed: T) {
    assert_eq!(a, equivalent);
    let keys = HashSet::from([a]);
    assert!(keys.contains(&equivalent));
    assert!(!keys.contains(&changed));
}

#[test]
fn equivalent_parts_reuse_memo_keys_and_visual_changes_get_new_keys() {
    let k = Kit::neutral(true);
    let input = InputPartStyle::from_kit(&k);
    memo_keys(input.radius(4.20), input.radius(4.25), input.radius(4.50));
    let button = ButtonPartStyle::from_kit(&k, ButtonVariant::Outline);
    memo_keys(button.height(36.0), button.height(36.1), button.height(36.25));
    let tab = TabPartStyle::from_kit(&k);
    memo_keys(tab.indicator_thickness(2.5), tab.indicator_thickness(2.4), tab.indicator_thickness(2.75));
    let popup = PopupListPartStyle::from_kit(&k).focused_row_fill(LOCAL);
    let next_color = Color { r: f32::from_bits(LOCAL.r.to_bits() + 1), ..LOCAL };
    memo_keys(popup, popup.focused_row_fill(LOCAL), popup.focused_row_fill(next_color));
    let bar = ScrollBarStyle::from_kit(&k).width(7.12).radius(1.75).track(REST);
    memo_keys(bar.track_offset(0.0, 0.0), bar.track_offset(-0.0, -0.0), bar.track_offset(0.0, 0.01));
    memo_keys(bar, bar.width(7.12), bar.width(7.13));
}

#[test]
fn input_and_button_parts_resolve_in_kit_and_widget_scope() {
    fn view(edit: &TextEdit, _: &mut Cx<TextEdit>) -> El {
        let k = Kit::neutral(true);
        let input = InputPartStyle::from_kit(&k).rest_fill(REST).hover_fill(HOVER).focus_fill(FOCUS)
            .invalid_fill(LOCAL).border_color(INK).radius(7.0).min_height(64.0).padding_y(0.0);
        let button = ButtonPartStyle::from_kit(&k, ButtonVariant::Outline).rest_fill(REST)
            .hover_fill(HOVER).press_fill(FOCUS).disabled_fill(LOCAL).ink(INK).height(35.0);
        let k = k.with_input_part_style(input).with_outline_button_part_style(button);
        let outline = |label| Button::new(label).variant(ButtonVariant::Outline);
        col().w_full().gap(4.0)
            .child(row().gap(8.0)
                .child(outline("Inherited").on_press(|_: &mut TextEdit| {}).build(&k).key("button"))
                .child(outline("Local").part_style(button.rest_fill(LOCAL).height(43.0)).build(&k).key("button-local"))
                .child(outline("Disabled").disabled(true).build(&k).key("button-disabled"))
                .child(outline("Hovered").state(State::Hover).build(&k).key("button-hover"))
                .child(IconButton::new(k.glyph.search).label("Search").part_style(button.height(30.0))
                    .state(State::Pressed).build(&k).key("icon")))
            .child(TextInput::new(edit).label("Input").on_edit(|edit: &mut TextEdit| edit).build(&k).key("input"))
            .child(TextInput::new(edit).part_style(input.focus_fill(HOVER).min_height(39.0))
                .state(State::Focus).build(&k).key("input-local"))
            .child(TextArea::new(edit).rows(1).build(&k).key("area"))
            .child(TextArea::new(edit).rows(1).part_style(input.min_height(42.0))
                .invalid(true).build(&k).key("area-local"))
    }

    let mut app = TestApp::new((550.0, 380.0), TextEdit::default(), view);
    let assert_skin = |app: &TestApp<TextEdit>, key, height, fill| {
        let e = app.key(key);
        assert_eq!(e.rect[3], height, "height of {key}");
        assert_eq!(e.fill, fill, "fill of {key}");
    };
    assert_skin(&app, "button", 35.0, REST);
    assert_skin(&app, "button-local", 43.0, LOCAL);
    assert_skin(&app, "button-disabled", 35.0, LOCAL);
    assert_skin(&app, "button-hover", 35.0, HOVER);
    assert_skin(&app, "icon", 30.0, FOCUS);
    assert_skin(&app, "input", 64.0, REST);
    assert_skin(&app, "input-local", 39.0, HOVER);
    assert_skin(&app, "area", 64.0, REST);
    assert_skin(&app, "area-local", 42.0, LOCAL);
    assert_eq!(app.key("input").border_color, Some(INK));
    assert_eq!(app.key("area").radius, 7.0);

    let [x, y, w, h] = app.key("input").rect;
    app.tap_point(x + w / 2.0, y + h / 2.0);
    app.advance(0.2);
    assert_skin(&app, "input", 64.0, FOCUS);
}

fn popup_skin(k: &Kit) -> PopupListPartStyle {
    PopupListPartStyle::from_kit(k).surface_fill(REST).focused_row_fill(HOVER).selected_row_fill(FOCUS)
        .row_ink(INK).border_color(LOCAL).row_height(34.0).row_radius(5.0).radius(9.0)
}

#[test]
fn anchored_popup_parts_override_kit_defaults_without_recoloring_the_palette() {
    fn view(local: &bool, _: &mut Cx<bool>) -> El {
        let k = Kit::neutral(true);
        let style = popup_skin(&k);
        let k = k.with_popup_list_part_style(style);
        let mut layer = Vec::new();
        let mut popup = PopupList::<bool>::new("suggestions", "anchor").side(Side::Bottom).active(Some(0))
            .items([PopupItem::new("suggestion", "Matching item")]);
        if *local {
            popup = popup.part_style(style.surface_fill(LOCAL).focused_row_fill(FOCUS).row_height(42.0));
        }
        popup.build(&k, &mut layer);
        root(col().child(el().key("anchor").size(140.0, 30.0)), layer)
    }
    for (local, fill, row_fill, height) in [(false, REST, HOVER, 34.0), (true, LOCAL, FOCUS, 42.0)] {
        let mut app = TestApp::new((480.0, 340.0), local, view);
        app.settle();
        let surface = app.key("suggestions-content");
        assert_eq!(surface.fill, fill);
        assert_eq!(surface.radius, 9.0);
        assert_eq!(surface.border_color, Some(LOCAL));
        let item = app.key("suggestions-option-suggestion");
        assert_eq!(item.fill, row_fill);
        assert_eq!(item.rect[3], height);
        assert_eq!(item.radius, 5.0);
        let label = app.elements().into_iter().find(|e| e.text.as_deref() == Some("Matching item")).unwrap();
        assert_eq!(label.text_color, Some(INK));
    }
}

#[test]
fn select_and_combobox_inherit_popup_surface_and_option_parts() {
    fn select_view(_: &(), _: &mut Cx<()>) -> El {
        let k = Kit::neutral(true);
        let style = popup_skin(&k);
        let k = k.with_popup_list_part_style(style);
        let mut layer = Vec::new();
        let trigger = Select::new("choice", &["Chosen", "Other"]).current(Some("Chosen")).open(true)
            .build(&k, &mut layer);
        root(col().child(trigger), layer)
    }
    fn combo_view(s: &ComboboxState, _: &mut Cx<ComboboxState>) -> El {
        let k = Kit::neutral(true);
        let style = popup_skin(&k);
        let k = k.with_popup_list_part_style(style);
        let mut layer = Vec::new();
        let options = [ComboboxOption::new("chosen", "Chosen"), ComboboxOption::new("other", "Other")];
        let trigger = Combobox::new("search", s, &options, |s| s).current(Some("chosen")).build(&k, &mut layer);
        root(col().child(trigger), layer)
    }

    let mut select = TestApp::new((440.0, 340.0), (), select_view);
    select.settle();
    assert_eq!(select.key("choice-content").fill, REST);
    let selected = select.key("option0");
    assert_eq!(selected.fill, FOCUS);
    assert_eq!(selected.rect[3], 34.0);

    let mut state = ComboboxState::default();
    let _ = state.step(ComboboxEvent::Toggle { current: Some("other") });
    let mut combo = TestApp::new((440.0, 340.0), state, combo_view);
    combo.settle();
    assert_eq!(combo.key("search-content").border_color, Some(LOCAL));
    assert_eq!(combo.key("search-content").radius, 9.0);
    let selected = combo.key("search-option-chosen");
    assert_eq!(selected.fill, FOCUS);
    assert_eq!(selected.rect[3], 34.0);
    assert_eq!(combo.key("search-option-other").fill, HOVER);
}

#[test]
fn tab_and_scroll_bar_parts_change_the_rendered_geometry() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        let k = Kit::neutral(true);
        let tab = TabPartStyle::from_kit(&k).height(35.0).strip_fill(REST).active_fill(LOCAL)
            .inactive_fill(FOCUS).hover_fill(HOVER).indicator_color(INK).indicator_thickness(3.0);
        let bar = ScrollBarStyle::from_kit(&k).always_visible().width(8.0).hover_width(8.0).radius(1.25).track(REST);
        let k = k.with_tab_part_style(tab).with_scroll_bar_style(bar);
        let tabs = |key, id| TabStrip::<()>::new(key, TabOrientation::Horizontal)
            .tabs([TabItem::new(id, "Active"), TabItem::new("inactive", "Inactive")]).active(Some(id));
        col().w_full().gap(8.0)
            .child(tabs("tabs", "default").build(&k))
            .child(tabs("local-tabs", "local").part_style(tab.height(47.0).indicator_thickness(5.0)).build(&k))
            .child(k.scroll_bar(col().w(180.0).h(64.0).scroll(ScrollSpec { stick_bottom: false })
                .child(el().w_full().h(320.0))))
    }
    let mut app = TestApp::new((460.0, 300.0), (), view);
    app.settle();
    assert_eq!(app.key("tabs").fill, REST);
    assert_eq!(app.key("t-default").rect[3], 35.0);
    assert_eq!(app.key("t-local").rect[3], 47.0);
    let elements = app.elements();
    let indicator = |tab: &str| elements.iter().find(|e| e.path.ends_with(&format!("/t-{tab}/pill/active-indicator"))).unwrap();
    assert_eq!(indicator("default").rect[3], 3.0);
    assert_eq!(indicator("local").rect[3], 5.0);
    assert_eq!(indicator("local").fill, INK);
    let thumb = app.key("thumb");
    assert_eq!(thumb.radius, 1.25);
    assert_eq!(thumb.rect[2], 8.0);
}
