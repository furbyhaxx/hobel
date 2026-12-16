//! Exercise anchored geometry in the running layout.

use hobel::{Cx, El, Env, Runtime, ScrollSpec, col, el, text};
use hobel_fluent::{Button, FluentTheme, Popover};
use hobel_kit::Placement;

fn at_edge(placement: &Placement, cx: &mut Cx<Placement>) -> El {
    let theme = FluentTheme::for_window(cx);
    let kit = theme.kit(cx.system_dark());
    let mut layers = Vec::new();
    let trigger = Button::new("anchor", "Anchor").build(&theme, |_: &mut Placement, _| {});
    let anchor = Popover::new("edge", "At the edge", trigger)
        .open(true)
        .placement(*placement)
        .width(160.0)
        .content(text("Context").font(FluentTheme::BODY).color(theme.text()))
        .build(&theme, &kit, &mut layers, |_: &mut Placement, _| {});
    let inset = Some(2.0);
    let anchor = match placement {
        Placement::Top => anchor.pin(Some(140.0), inset, None, None),
        Placement::Bottom => anchor.pin(Some(140.0), None, None, inset),
        Placement::Left => anchor.pin(inset, Some(110.0), None, None),
        Placement::Right => anchor.pin(None, Some(110.0), inset, None),
        _ => unreachable!(),
    };
    el().w_full().h_full().child(anchor).children(layers)
}

fn rect<S: 'static>(runtime: &Runtime<S>, key: &str) -> [f32; 4] {
    runtime
        .elements()
        .into_iter()
        .find(|item| item.key.as_deref() == Some(key) && !item.exiting)
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}

#[test]
fn popover_flips_inward_at_every_window_edge() {
    for side in [
        Placement::Top,
        Placement::Bottom,
        Placement::Left,
        Placement::Right,
    ] {
        let mut rt = Runtime::new(side, at_edge, (360.0, 260.0), Env::default());
        rt.frame(0.016);
        let [ax, ay, aw, ah] = rect(&rt, "anchor");
        let [x, y, w, h] = rect(&rt, "edge-content");
        assert!(
            x >= 0.0 && y >= 0.0 && x + w <= 360.0 && y + h <= 260.0,
            "{side:?}: {x} {y} {w} {h}"
        );
        match side {
            Placement::Top => assert!(y >= ay + ah),
            Placement::Bottom => assert!(y + h <= ay),
            Placement::Left => assert!(x >= ax + aw),
            Placement::Right => assert!(x + w <= ax),
            _ => unreachable!(),
        }
    }
}

#[test]
fn popover_follows_its_anchor_through_a_scrolling_viewport() {
    fn view(_: &(), cx: &mut Cx<()>) -> El {
        let theme = FluentTheme::for_window(cx);
        let kit = theme.kit(cx.system_dark());
        let mut layers = Vec::new();
        let trigger = Button::new("anchor", "Anchor").build(&theme, |_: &mut (), _| {});
        let anchor = Popover::new("following", "Following", trigger)
            .open(true)
            .content(text("Context").font(FluentTheme::BODY).color(theme.text()))
            .build(&theme, &kit, &mut layers, |_: &mut (), _| {});
        el().w_full()
            .h_full()
            .child(
                col()
                    .key("viewport")
                    .w_full()
                    .h(240.0)
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(el().h(90.0))
                    .child(anchor)
                    .child(el().h(240.0)),
            )
            .children(layers)
    }
    let mut rt = Runtime::new((), view, (360.0, 260.0), Env::default());
    rt.frame(0.016);
    let anchor_before = rect(&rt, "anchor");
    let overlay_before = rect(&rt, "following-content");
    rt.update(|_, tx| tx.scroll_to_instant("viewport", 0.0, 40.0));
    rt.frame(0.016);
    let anchor_after = rect(&rt, "anchor");
    let overlay_after = rect(&rt, "following-content");
    assert!(anchor_after[1] < anchor_before[1] - 20.0);
    assert!(
        ((anchor_after[1] - anchor_before[1]) - (overlay_after[1] - overlay_before[1])).abs()
            <= 1.0
    );
}

#[test]
fn modal_drawer_respects_safe_area_captions_and_virtual_keyboard() {
    use hobel_fluent::{Drawer, DrawerViewport};

    fn view(_: &(), cx: &mut Cx<()>) -> El {
        let theme = FluentTheme::for_window(cx);
        let kit = theme.kit(cx.system_dark());
        let mut layers = Vec::new();
        Drawer::new("panel", "Options", text("Settings").font(FluentTheme::BODY)).modal(
            "opener",
            DrawerViewport::from_context(cx),
            &theme,
            &kit,
            &mut layers,
            |_: &mut (), _| {},
        );
        el().w_full().h_full().children(layers)
    }

    let mut rt = Runtime::new((), view, (330.0, 640.0), Env::default());
    let mut chrome = hobel::ChromeInsets::default();
    chrome.height = 48.0;
    rt.set_chrome_insets(chrome);
    rt.set_safe_area([12.0, 44.0, 33.0, 22.0]);
    rt.set_keyboard_inset(96.0);
    for _ in 0..100 {
        rt.frame(0.016);
    }
    let [x, y, w, h] = rect(&rt, "panel");
    assert_eq!((x, y, x + w, y + h), (22.0, 48.0, 286.0, 544.0));
}

#[test]
fn reduced_motion_mounts_drawer_contents_at_full_opacity() {
    use hobel_fluent::{Drawer, DrawerViewport};

    fn view(open: &bool, cx: &mut Cx<bool>) -> El {
        let theme = FluentTheme::for_window(cx);
        let mut layers = Vec::new();
        if *open {
            Drawer::new("panel", "Options", text("Settings").key("body"))
                .footer(text("Done").key("footer"))
                .modal(
                    "opener",
                    DrawerViewport::from_context(cx),
                    &theme,
                    &theme.kit(cx.system_dark()),
                    &mut layers,
                    |open: &mut bool, _| *open = false,
                );
        }
        el().w_full().h_full().children(layers)
    }

    let mut rt = Runtime::new(false, view, (640.0, 480.0), Env::default());
    rt.set_system_reduced_motion(true);
    rt.frame(0.0);
    rt.update(|open, tx| {
        *open = true;
        tx.animated();
    });
    rt.frame(0.016);
    let elements = rt.elements();
    for key in ["panel-close", "body", "footer"] {
        let item = elements
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap();
        assert_eq!(item.opacity, 1.0, "{key} faded in");
    }
}
