use hobel::{
    Anim, Color, Cx, El, Spring, SystemContrast, TextEdit, Transition, col, el, test::TestApp,
};
use hobel_islands::{
    IslandsDensity, IslandsPalette, IslandsScope, IslandsTheme, IslandsTransition, icons,
};
use hobel_kit::{
    Button, ButtonVariant, PopupItem, PopupList, TabStrip, TextInput, root,
    shell::{TabItem, TabOrientation},
};
use std::{cell::Cell, collections::HashSet};

fn contrast() -> SystemContrast {
    SystemContrast {
        window: Color::WHITE,
        text: Color::BLACK,
        highlight: Color::BLACK,
        highlight_text: Color::WHITE,
        button: Color::BLACK,
        button_text: Color::WHITE,
        disabled: Color::BLACK,
        link: Color::BLACK,
    }
}

#[test]
fn audited_pairs_pass_wcag_aa() {
    fn check(ink: Color, surface: Color, floor: f32) {
        let (a, b) = (ink.luminance(), surface.luminance());
        let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
        assert!(ratio >= floor, "{ink:?} on {surface:?}: {ratio} < {floor}");
    }
    for palette in [
        IslandsPalette::JetBrainsDark,
        IslandsPalette::DeepNavy,
        IslandsPalette::CoolSlate,
    ] {
        let t = IslandsTheme::new(palette).tokens();
        for surface in [t.frame, t.island, t.layer_1, t.layer_2, t.selection] {
            for ink in [
                t.text_primary,
                t.text_secondary,
                t.ok,
                t.warn,
                t.danger,
                t.info,
            ] {
                check(ink, surface, 4.5);
            }
            for edge in [t.border_strong, t.border_focus, t.on_button] {
                check(edge, surface, 3.0);
            }
        }
        for surface in [t.frame, t.island, t.layer_1] {
            check(t.text_muted, surface, 4.5);
            check(t.border_active, surface, 3.0);
        }
        check(t.on_button, t.button_fill, 4.5);
        check(t.border_focus, t.button_fill, 3.0);
        for (i, ink) in t.agent_palette.iter().enumerate() {
            assert!(!t.agent_palette[..i].contains(ink));
        }
    }
}

#[test]
fn density_and_parts_reach_rendered_controls() {
    fn view(edit: &TextEdit, cx: &mut Cx<TextEdit>) -> El {
        let theme = IslandsTheme::from_context(cx).density(IslandsDensity::Compact);
        let kit = theme.kit();
        col()
            .w_full()
            .child(
                TextInput::new(edit)
                    .label("Filter")
                    .build(&kit)
                    .key("filter"),
            )
            .child(
                Button::new("Back")
                    .variant(ButtonVariant::Outline)
                    .build(&kit)
                    .key("back"),
            )
            .child(
                Button::new("Apply")
                    .part_style(theme.filled_button_part_style(&kit))
                    .build(&kit)
                    .key("apply"),
            )
            .child(
                TabStrip::<TextEdit>::new("tabs", TabOrientation::Horizontal)
                    .tabs([TabItem::new("active", "Active")])
                    .active(Some("active"))
                    .build(&kit),
            )
    }
    let mut app = TestApp::new((480.0, 440.0), TextEdit::default(), view);
    let t = IslandsTheme::default().tokens();
    assert_eq!(app.key("filter").border_color, Some(t.border_active));
    assert_eq!(app.key("filter").radius, 4.0);
    assert_eq!(app.key("back").radius, 4.0);
    assert_eq!(app.key("apply").fill, t.button_fill);
    assert_eq!(app.key("t-active").rect[3], 28.0);
    app.set_touch(true);
    app.settle();
    assert!(app.key("back").rect[3] >= 44.0);
    app.runtime_mut().set_system_text_scale(2.0);
    app.settle();
    assert!(app.key("t-active").rect[3] >= 56.0);
}

#[test]
fn anchored_popup_and_trigger_share_a_scope_across_system_changes() {
    fn view(_: &(), cx: &mut Cx<()>) -> El {
        let window = IslandsTheme::new(IslandsPalette::DeepNavy).for_window(cx);
        let child = IslandsScope::new(window)
            .palette(IslandsPalette::JetBrainsDark)
            .density(IslandsDensity::Compact);
        let mut layer = Vec::new();
        PopupList::<()>::new("options", "trigger")
            .active(Some(0))
            .items([PopupItem::new("item", "Item")])
            .build(&child.kit(), &mut layer);
        root(
            col()
                .child(
                    el().size(140.0, 32.0)
                        .key("sibling")
                        .fill(window.tokens().island),
                )
                .child(
                    el().size(140.0, 32.0)
                        .key("trigger")
                        .fill(child.theme().tokens().island),
                ),
            layer,
        )
    }
    let mut app = TestApp::new((480.0, 350.0), (), view);
    app.settle();
    let child = IslandsTheme::default().tokens();
    assert_ne!(app.key("sibling").fill, child.island);
    assert_eq!(app.key("trigger").fill, child.island);
    assert_eq!(
        Some(app.key("options-content").fill),
        hobel::color::hex("#2b2d30")
    );
    assert_eq!(app.key("options-content").radius, 8.0);
    let item = app.key("options-option-item");
    assert_eq!(Some(item.fill), hobel::color::hex("#2e436e"));
    assert_eq!(item.rect[3], 24.0);
    let colors = contrast();
    app.runtime_mut().set_system_contrast(Some(colors));
    app.settle();
    for key in ["trigger", "sibling", "options-content"] {
        assert_eq!(app.key(key).fill, colors.window);
    }
    assert_eq!(app.key("options-option-item").fill, colors.highlight);
    app.runtime_mut().set_system_contrast(None);
    app.settle();
    assert_eq!(app.key("options-option-item").fill, child.selection);
}

#[test]
fn window_preferences_change_memo_keys_and_disable_every_motion_role() {
    fn view(state: &Cell<IslandsTheme>, cx: &mut Cx<Cell<IslandsTheme>>) -> El {
        state.set(
            *IslandsScope::from_context(cx)
                .palette(IslandsPalette::CoolSlate)
                .theme(),
        );
        el()
    }
    let mut app = TestApp::new((360.0, 740.0), Cell::new(IslandsTheme::default()), view);
    let mut seen = HashSet::from([app.state().get()]);
    for reduced in [true, false] {
        app.runtime_mut().set_system_reduced_motion(reduced);
        app.runtime_mut()
            .set_system_contrast((!reduced).then(contrast));
        app.settle();
        let theme = app.state().get();
        assert!(seen.insert(theme));
        assert_eq!(theme.is_reduced_motion(), reduced);
        assert_eq!(theme.is_forced_colors(), !reduced);
        if !reduced {
            let t = theme.tokens();
            assert_eq!(
                (t.selection, t.selection_ink),
                (contrast().highlight, contrast().highlight_text)
            );
            let kit = theme.kit();
            assert_eq!(kit.forced, Some(contrast().highlight));
            assert_eq!(kit.c.knob_on, contrast().highlight_text);
            assert_eq!(t.agent_palette, [contrast().text; 6]);
            assert_eq!(t.button_fill, contrast().button);
            assert_eq!(t.on_button, contrast().button_text);
        }
        for role in [
            IslandsTransition::Overlay,
            IslandsTransition::Drawer,
            IslandsTransition::Sheet,
            IslandsTransition::DockMorph,
            IslandsTransition::SplitReflow,
        ] {
            assert_eq!(theme.spring(role), Spring::NONE);
            assert_eq!(theme.animation(role), Anim::INSTANT);
            assert_eq!(theme.transition(role), Transition::none());
        }
    }
}

#[test]
fn workbench_names_are_unique_sorted_and_resolve_to_vectors() {
    assert!(icons::entries().windows(2).all(|p| p[0].0 < p[1].0));
    for &(name, icon) in icons::entries() {
        assert!(icons::lookup(name).is_some_and(|found| std::ptr::eq(found, icon)));
    }
    assert!(
        icons::lookup("sidebar_left").is_some_and(|i| std::ptr::eq(i, &hobel_icons::PANEL_LEFT))
    );
    assert!(icons::lookup("missing").is_none());
}
