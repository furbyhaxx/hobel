use hobel::{
    ChromeInsets, Cx, Direction, El, Env, Key, KeyEvent, Runtime, TextEdit, TitlebarAction, col,
    el, row,
};
use hobel_fluent::{Button, ButtonAppearance, FluentTheme, SearchBox, TitleBar};

fn activate(view: fn(&u32, &mut Cx<u32>) -> El) -> u32 {
    let mut runtime = Runtime::new(0, view, (320.0, 100.0), Env::default());
    runtime.frame(0.0);
    for key in [Key::Tab, Key::Enter] {
        runtime.key(KeyEvent {
            key,
            mods: Default::default(),
        });
        runtime.frame(0.02);
    }
    runtime.state
}

#[test]
fn a_disabled_action_is_skipped_by_keyboard_navigation() {
    fn view(_: &u32, cx: &mut Cx<u32>) -> El {
        let theme = FluentTheme::from_context(cx);
        col()
            .child(
                Button::new("disabled", "Unavailable")
                    .disabled(true)
                    .build(&theme, |count: &mut u32, _| *count += 100),
            )
            .child(Button::new("enabled", "Add").build(&theme, |count: &mut u32, _| *count += 1))
    }
    assert_eq!(activate(view), 1);
}

fn header(rtl: &bool, cx: &mut Cx<bool>) -> El {
    let theme = FluentTheme::from_context(cx);
    let direction = if *rtl { Direction::Rtl } else { Direction::Ltr };
    TitleBar::new(
        "header",
        "A long title to truncate when the remaining space is smaller",
    )
    .direction(direction)
    .trailing(el().key("slot-content").size(32.0, 24.0))
    .build(cx, &theme)
}

#[test]
fn the_header_reserves_physical_sides_and_the_full_screen_reveal() {
    for rtl in [false, true] {
        let mut runtime = Runtime::new(rtl, header, (320.0, 120.0), Env::default());
        let mut insets = ChromeInsets::default().with_top(18.0);
        insets.leading = 50.0;
        insets.trailing = 90.0;
        insets.height = 44.0;
        runtime.set_chrome_insets(insets);
        runtime.frame(0.0);
        let elements = runtime.elements();
        let rect = |key| {
            elements
                .iter()
                .find(|el| el.key.as_deref() == Some(key))
                .unwrap()
                .rect
        };
        let [band_left, band_top, _, band_height] = rect("band");
        assert_eq!((band_left, band_top, band_height), (0.0, 18.0, 44.0));
        let slot_left = rect("slot-content")[0];
        assert_eq!(slot_left, if rtl { 62.0 } else { 186.0 });
        let [title_left, _, title_width, _] = rect("title");
        assert!(title_left >= 62.0);
        assert!(title_left + title_width <= 218.0);
    }
}

#[test]
fn free_header_space_drags_but_the_trailing_slot_keeps_its_press() {
    let mut runtime = Runtime::new(false, header, (320.0, 100.0), Env::default());
    let mut insets = ChromeInsets::default();
    insets.height = 44.0;
    runtime.set_chrome_insets(insets);
    runtime.frame(0.0);
    let [x, y, w, h] = runtime
        .elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some("slot-content"))
        .unwrap()
        .rect;
    let click = |runtime: &mut Runtime<bool>, x, y| {
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.pointer_move(x - 10.0, y);
        let action = runtime.take_titlebar_action();
        runtime.pointer_up(x, y);
        action
    };
    assert_eq!(click(&mut runtime, x + w / 2.0, y + h / 2.0), None);
    assert_eq!(click(&mut runtime, 100.0, 22.0), Some(TitlebarAction::Drag));
}

#[test]
fn centered_titlebar_search_keeps_its_input_and_clears_on_escape() {
    fn view(query: &TextEdit, cx: &mut Cx<TextEdit>) -> El {
        let theme = FluentTheme::from_context(cx);
        TitleBar::new("header", "Notebook")
            .center(row().w(140.0).child(SearchBox::field(
                "search",
                "Search notes",
                "Clear search",
                query,
                &theme,
                |query| query,
            )))
            .build(cx, &theme)
    }
    let mut runtime = Runtime::new(TextEdit::new("river"), view, (440.0, 100.0), Env::default());
    let mut insets = ChromeInsets::default();
    insets.trailing = 138.0;
    insets.height = 48.0;
    runtime.set_chrome_insets(insets);
    runtime.frame(0.0);
    let [x, y, w, h] = runtime
        .elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some("search"))
        .unwrap()
        .rect;
    assert!(x + w < 440.0 - insets.trailing);
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_move(x + 10.0, y);
    runtime.pointer_up(x + 10.0, y);
    assert_eq!(runtime.take_titlebar_action(), None);
    runtime.frame(0.02);
    runtime.key(KeyEvent {
        key: Key::Escape,
        mods: Default::default(),
    });
    runtime.frame(0.04);
    assert!(runtime.state.text.is_empty());
}

#[test]
fn text_meets_the_contrast_target_on_standard_primary_and_neutral_buttons() {
    fn view(_: &(), cx: &mut Cx<()>) -> El {
        let theme = FluentTheme::from_context(cx);
        col()
            .fill(theme.canvas())
            .child(
                Button::new("primary", "Save")
                    .appearance(ButtonAppearance::Primary)
                    .build(&theme, |_: &mut (), _| {}),
            )
            .child(Button::new("secondary", "Cancel").build(&theme, |_: &mut (), _| {}))
    }
    for dark in [false, true] {
        let mut runtime = Runtime::new((), view, (320.0, 100.0), Env::new(dark, 1.0));
        runtime.frame(0.0);
        let elements = runtime.elements();
        for (key, label) in [("primary", "Save"), ("secondary", "Cancel")] {
            let fill = elements
                .iter()
                .find(|el| el.key.as_deref() == Some(key))
                .unwrap()
                .fill;
            let ink = elements
                .iter()
                .find(|el| el.text.as_deref() == Some(label))
                .unwrap()
                .text_color
                .unwrap();
            let (ink, fill) = (ink.luminance(), fill.luminance());
            assert!(
                (ink.max(fill) + 0.05) / (ink.min(fill) + 0.05) >= 4.5,
                "{key} (dark = {dark})"
            );
        }
    }
}

#[test]
fn centered_slots_prefer_the_window_midpoint_then_clear_physical_captions() {
    let mut chrome = ChromeInsets::default();
    chrome.trailing = 138.0;
    for (direction, expected) in [
        (Direction::Ltr, (148.0, 422.0)),
        (Direction::Rtl, (286.0, 422.0)),
    ] {
        assert_eq!(
            chrome.centered_slot(direction, 720.0, 480.0, 148.0, 12.0),
            expected
        );
        assert_eq!(
            chrome.centered_slot(direction, 1502.0, 480.0, 148.0, 12.0),
            (511.0, 480.0)
        );
    }
    use hobel_fluent::PaneMode;
    assert_eq!(
        [719.0, 720.0, 999.0, 1000.0].map(PaneMode::at),
        [
            PaneMode::Menu,
            PaneMode::Rail,
            PaneMode::Rail,
            PaneMode::Expanded
        ]
    );
}

#[test]
fn a_dropdown_tracks_its_anchor_and_caps_it_to_the_viewport() {
    fn view(_: &(), cx: &mut Cx<()>) -> El {
        col()
            .w_full()
            .h_full()
            .child(el().key("trigger").size(cx.window_size().0 * 0.75, 34.0))
            .child(col().key("popup").w(35.0).h(42.0).dropdown("trigger", 0.0))
    }
    let mut runtime = Runtime::new((), view, (400.0, 240.0), Env::default());
    for width in [400.0, 320.0] {
        runtime.set_viewport((width, 240.0), 1.0);
        runtime.frame(0.016);
        let popup = runtime
            .elements()
            .into_iter()
            .find(|el| el.key.as_deref() == Some("popup"))
            .unwrap();
        assert_eq!(popup.rect[2], width * 0.75);
        assert_eq!(popup.rect[1], 34.0);
    }
}

#[test]
fn accent_changes_reach_the_same_mounted_button() {
    fn view(_: &(), cx: &mut Cx<()>) -> El {
        Button::new("pick", "Select")
            .appearance(ButtonAppearance::Primary)
            .build(&FluentTheme::from_context(cx), |_: &mut (), _| {})
    }
    let mut runtime = Runtime::new((), view, (200.0, 80.0), Env::new(true, 1.0));
    for dark in [hobel::Color::WHITE, hobel::Color::BLACK] {
        runtime.set_system_accent(hobel::SystemAccent::new(hobel::Color::TRANSPARENT, dark));
        runtime.frame(1.0);
        assert_eq!(
            runtime
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("pick"))
                .unwrap()
                .fill,
            dark
        );
    }
    let contrast = hobel::SystemContrast {
        window: hobel::Color::BLACK,
        text: hobel::Color::WHITE,
        highlight: hobel::Color::WHITE,
        highlight_text: hobel::Color::BLACK,
        disabled: hobel::Color::WHITE,
        button: hobel::Color::BLACK,
        button_text: hobel::Color::WHITE,
        link: hobel::Color::WHITE,
    };
    runtime.set_system_contrast(Some(contrast));
    runtime.frame(1.0);
    assert_eq!(
        runtime
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("pick"))
            .unwrap()
            .fill,
        contrast.highlight
    );
}

#[test]
fn icon_names_cover_both_weights_and_localized_variants() {
    use hobel_fluent::icons::IconSet;
    for face in [IconSet::Regular, IconSet::Filled] {
        assert!(face.glyph("home_20").is_some());
        assert!(face.glyph("text_underline_20_bg").is_some());
        assert!(face.glyph("unknown icon").is_none());
        assert!(face.entries().windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}

#[test]
fn selection_skins_keep_radio_bounds_and_use_the_window_accent() {
    use hobel_fluent::controls::{Checkbox, RadioItem};
    fn view(checked: &bool, cx: &mut Cx<bool>) -> El {
        let theme = FluentTheme::for_window(cx);
        let kit = theme.kit(cx.system_dark());
        col()
            .items_start()
            .child(
                RadioItem::new("Select", *checked)
                    .on_select(|s: &mut bool| *s = !*s)
                    .build(&kit)
                    .key("radio"),
            )
            .child(
                Checkbox::new(*checked)
                    .label("Include")
                    .on_toggle(|s: &mut bool| *s = !*s)
                    .build(&kit),
            )
    }
    for dark in [true, false] {
        let mut rt = Runtime::new(false, view, (240.0, 120.0), Env::new(dark, 1.0));
        let accent = hobel::Color {
            r: 0.2,
            g: 0.6,
            b: 0.4,
            a: 1.0,
        };
        rt.set_system_accent(hobel::SystemAccent::new(accent, accent));
        rt.frame(0.0);
        let faces = |rt: &Runtime<bool>| {
            rt.elements()
                .into_iter()
                .filter(|e| e.key.as_deref() == Some("control"))
                .collect::<Vec<_>>()
        };
        let before = faces(&rt);
        let [x, y, w, h] = before[0].rect;
        rt.pointer_move(x + w / 2.0, y + h / 2.0);
        assert_eq!(rt.cursor(), hobel::Cursor::Pointer);
        rt.pointer_down(x + w / 2.0, y + h / 2.0);
        rt.pointer_up(x + w / 2.0, y + h / 2.0);
        for _ in 0..60 {
            rt.frame(0.016);
        }
        assert!(rt.state);
        let after = faces(&rt);
        assert_eq!(before[0].rect, after[0].rect);
        assert_eq!(&after[0].rect[2..], &[16.0, 16.0]);
        assert_eq!(after[1].fill, accent);
        let dot = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("dot"))
            .unwrap();
        assert_eq!(&dot.rect[2..], &[5.0, 5.0]);
    }
}

#[test]
fn fluent_tabs_use_one_tab_stop_and_follow_rtl_in_manual_mode() {
    use hobel_fluent::{TabActivation, TabBar, TabItem};

    fn view(selected: &usize, cx: &mut Cx<usize>) -> El {
        let t = FluentTheme::for_window(cx);
        let (list, panel) = TabBar::new("settings", "Settings sections", *selected)
            .tabs([
                TabItem::new("account", "Account"),
                TabItem::new("billing", "Billing").disabled(true),
                TabItem::new("privacy", "Privacy"),
            ])
            .activation(TabActivation::Manual)
            .build_parts(&t, |selected, index, _, _| *selected = index);
        col().dir(Direction::Rtl).child(list).children(panel)
    }
    let mut app = Runtime::new(0usize, view, (400.0, 150.0), Env::default());
    app.frame(0.0);
    let focused = |app: &Runtime<usize>, key| {
        app.elements()
            .iter()
            .any(|el| el.focused && el.key.as_deref() == Some(key))
    };
    let press = |app: &mut Runtime<usize>, key| {
        app.key(KeyEvent {
            key,
            mods: Default::default(),
        });
        app.frame(0.016);
    };
    press(&mut app, Key::Tab);
    assert!(focused(&app, "settings-tab-0"));
    press(&mut app, Key::Left);
    assert!(focused(&app, "settings-tab-2"));
    assert_eq!(app.state, 0);
    press(&mut app, Key::Enter);
    assert_eq!(app.state, 2);
    assert!(
        app.elements()
            .iter()
            .any(|el| el.key.as_deref() == Some("settings-panel-2") && el.role == "tabpanel")
    );
    press(&mut app, Key::Home);
    assert!(focused(&app, "settings-tab-0"));
    assert_eq!(app.state, 2);
}

#[test]
fn fluent_tooltip_uses_the_runtime_for_hover_focus_placement_and_escape() {
    use hobel::Side;
    use hobel_fluent::Tooltip;

    fn view(_: &bool, cx: &mut Cx<bool>) -> El {
        let theme = FluentTheme::for_window(cx);
        let trigger = Button::new("target", "Copy link").build(&theme, |_: &mut bool, _| {});
        hobel::el().w_full().h_full().child(
            Tooltip::new("Copy a shareable link to the clipboard.")
                .side(Side::Right)
                .build(trigger)
                .pin(None, Some(6.0), Some(4.0), None),
        )
    }

    let mut runtime = Runtime::new(false, view, (256.0, 120.0), Env::default());
    runtime.frame(0.0);
    let target = runtime
        .elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some("target"))
        .unwrap();
    let [x, y, w, h] = target.rect;
    runtime.pointer_move(x + w / 2.0, y + h / 2.0);
    runtime.frame(0.016);
    runtime.frame(0.25);
    assert!(runtime.help_tooltip().is_none());
    runtime.frame(0.25);
    let (_, tip) = runtime
        .help_tooltip()
        .expect("tooltip after the hover delay");
    assert!(tip[0] < x);
    assert!(tip[0] >= 0.0 && tip[1] >= 0.0 && tip[0] + tip[2] <= 256.0);

    runtime.pointer_move(6.0, 110.0);
    runtime.frame(0.12);
    assert!(runtime.help_tooltip().is_none());
    runtime.key(KeyEvent {
        key: Key::Tab,
        mods: Default::default(),
    });
    runtime.frame(0.016);
    assert!(runtime.help_tooltip().is_some());

    let tree = runtime.accessibility_tree();
    let button = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Copy link"))
        .unwrap();
    assert_eq!(
        button.1.description(),
        Some("Copy a shareable link to the clipboard.")
    );

    runtime.key(KeyEvent {
        key: Key::Escape,
        mods: Default::default(),
    });
    runtime.frame(0.12);
    assert!(runtime.help_tooltip().is_none());
    assert!(
        runtime
            .elements()
            .iter()
            .any(|el| el.key.as_deref() == Some("target") && el.focused)
    );
}
