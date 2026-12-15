use hobel::{ChromeInsets, Color, Cx, El, SystemContrast, col, el, test::TestApp, text};
use hobel_islands::{IslandsDensity, IslandsTheme, MainToolbar, PermissionDock};

fn controls(compact: &bool, cx: &mut Cx<bool>) -> El {
    let theme = IslandsTheme::default()
        .density(if *compact {
            IslandsDensity::Compact
        } else {
            IslandsDensity::Comfortable
        })
        .for_window(cx);
    let kit = theme.kit();
    let action = |s: &mut bool| *s = !*s;
    col()
        .fill(theme.tokens().frame)
        .w_full()
        .h_full()
        .child(
            MainToolbar {
                leading: Some(el().key("project").size(20., 20.)),
                center: Some(text("Search")),
                trailing: Some(el().key("context").size(20., 20.)),
            }
            .build(cx, theme),
        )
        .child(
            col().role("listbox").label("Items").child(
                theme
                    .list_row("Folder", Some(&hobel_icons::FOLDER), true)
                    .on_press(action)
                    .key("row"),
            ),
        )
        .child(
            theme
                .outlined_button(&kit, "Outline")
                .on_press(action)
                .build(&kit)
                .key("outline"),
        )
        .child(
            theme
                .filled_button(&kit, "Primary")
                .on_press(action)
                .build(&kit)
                .key("filled"),
        )
        .child(theme.tile(text("A")).key("tile"))
        .child(theme.popup(text("Commands")).key("popup"))
        .child(theme.accent_card(theme.tokens().warn, text("Notice")).key("card"))
        .child(
            PermissionDock::new("project/manifest", "Access required")
                .action("Allow once", "A", |s: &mut bool, _| *s = !*s)
                .build(theme, cx.window_size().1)
                .key("permission"),
        )
}
#[test]
fn desktop_controls_reserve_chrome_and_use_system_selection() {
    for size in [(1024., 768.), (1440., 900.)] {
        let mut app = TestApp::new(size, false, controls);
        let mut insets = ChromeInsets::default().with_top(16.);
        insets.leading = 80.;
        insets.trailing = 125.;
        app.runtime_mut().set_chrome_insets(insets);
        app.settle();
        assert!(app.key("project").rect[0] >= 80.);
        assert!(app.key("project").rect[1] >= 16.);
        assert!(app.key("context").rect[0] + 20. <= size.0 - 125.);
        assert_eq!(app.key("row").rect[3], 32.);
        assert_eq!(app.key("row").fill, IslandsTheme::default().tokens().selection);
        for (key, r) in [
            ("outline", 4.),
            ("filled", 4.),
            ("row", 4.),
            ("tile", 6.),
            ("card", 6.),
            ("popup", 8.),
        ] {
            assert_eq!(app.key(key).radius, r, "{key}");
        }
        assert!(app.key("permission").rect[3] <= size.1 * 0.55);
        app.assert_a11y_guidelines();
        app.tap_key("outline");
        app.settle();
        assert_eq!(app.key("row").rect[3], 24.);
        let black = Color::BLACK;
        let white = Color::WHITE;
        app.runtime_mut().set_system_contrast(Some(SystemContrast {
            window: white,
            text: black,
            highlight: black,
            highlight_text: white,
            button: black,
            button_text: white,
            disabled: black,
            link: black,
        }));
        app.runtime_mut().set_system_text_scale(2.);
        app.settle();
        assert_eq!(app.key("row").rect[3], 48.);
        assert_eq!(app.key("row").fill, black);
        let label = app.elements().into_iter().find(|e| e.text.as_deref() == Some("Folder"));
        assert_eq!(label.and_then(|e| e.text_color), Some(white));
        app.assert_a11y_guidelines();
        assert!(!app.tick());
    }
}
