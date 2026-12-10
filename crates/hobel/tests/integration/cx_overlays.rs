//! View-scoped overlay collector (`Cx::push_overlay` / `Cx::extend_overlays`).

use hobel::{col, el, memo, text, Color, Cx, El, Env, Key, KeyEvent, Mods, Runtime};

#[derive(Default)]
struct OverlayApp {
    open: bool,
    background_presses: usize,
    overlay_presses: usize,
    use_memo: bool,
    version: u32,
}

fn overlay_view(s: &OverlayApp, cx: &mut Cx<OverlayApp>) -> El {
    let body = col()
        .key("clipped")
        .size(120.0, 60.0)
        .clip_rounded(0.0)
        .child(
            el().key("bg-btn")
                .size(100.0, 40.0)
                .role("button")
                .focusable(true)
                .on_press(|s: &mut OverlayApp| s.background_presses += 1),
        );

    let push_modal = |cx: &mut Cx<OverlayApp>| {
        if s.open {
            cx.push_overlay(
                el().key("modal-scrim")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .fill(Color::BLACK.alpha(0.3)),
            );
            cx.push_overlay(
                col()
                    .key("modal-panel")
                    .role("dialog")
                    .absolute(150.0, 100.0)
                    .size(200.0, 120.0)
                    .fill(Color::WHITE)
                    .modal(true, |s: &mut OverlayApp| s.open = false)
                    .child(
                        el().key("modal-action")
                            .size(120.0, 40.0)
                            .role("button")
                            .focusable(true)
                            .autofocus()
                            .on_press(|s: &mut OverlayApp| s.overlay_presses += 1)
                            .child(text("Confirm")),
                    ),
            );
        }
    };

    if s.use_memo {
        let _ = memo("overlay-memo", s.version, || {
            push_modal(cx);
            el().key("memo-inner").size(10.0, 10.0)
        });
    } else {
        push_modal(cx);
    }

    col().key("app-root").w_full().h_full().child(body)
}

#[test]
fn unused_overlay_collector_preserves_root_path_without_wrapping() {
    let mut rt = Runtime::new(
        OverlayApp::default(),
        overlay_view,
        (400.0, 300.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    let els = rt.elements();
    assert!(!els
        .iter()
        .any(|e| e.key.as_deref() == Some("hobel-overlay-root")));
    assert_eq!(els[0].key.as_deref(), Some("app-root"));
    assert_eq!(els[0].path, "app-root");
}

#[test]
fn cx_push_overlay_escapes_clip_traps_modal_focus_dismisses_on_escape_and_survives_cycles() {
    let mut rt = Runtime::new(
        OverlayApp::default(),
        overlay_view,
        (400.0, 300.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);

    // Cycle open -> interact -> Escape -> reopen to verify HOBEL_PAINT_KEEP_STRICT=1 stability.
    for cycle in 1..=2 {
        rt.update(|s, _| s.open = true);
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);

        let panel = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("modal-panel"))
            .expect("modal-panel mounted");
        // Panel is placed at (150, 100), completely outside the 120x60 clipped container.
        assert!((panel.rect[0] - 150.0).abs() < 0.5 && (panel.rect[1] - 100.0).abs() < 0.5);

        // Modal traps focus inside the dialog; Tab stays on modal-action instead of jumping to bg-btn.
        assert_eq!(rt.presented_focus_key(), Some("modal-action"));
        rt.key(KeyEvent {
            key: Key::Tab,
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.presented_focus_key(), Some("modal-action"));

        // Pressing inside the overlay reaches overlay_presses, not background_presses.
        let (ax, ay) = rt.find("modal-action").expect("modal-action visible");
        rt.pointer_down(ax, ay);
        rt.pointer_up(ax, ay);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.overlay_presses, cycle);
        assert_eq!(rt.state.background_presses, 0);

        // Escape dismisses the modal.
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.open, "Escape dismissed modal");
        assert!(!rt
            .elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("modal-panel")));
    }
}

#[test]
fn cx_push_overlay_inside_memo_is_never_dropped_on_subsequent_commits() {
    let mut rt = Runtime::new(
        OverlayApp {
            open: true,
            use_memo: true,
            version: 1,
            ..Default::default()
        },
        overlay_view,
        (400.0, 300.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    assert!(rt
        .elements()
        .iter()
        .any(|e| e.key.as_deref() == Some("modal-panel")));

    // Trigger another commit without changing the memo's version.
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("modal-panel")),
        "overlay pushed inside a memo must remain mounted across commits"
    );
}

#[test]
fn retype_and_absorb_forward_pushed_overlays_without_duplicating_parents() {
    fn view(_: &(), cx: &mut Cx<()>) -> El {
        cx.push_overlay(el().key("outer-ov").absolute(0.0, 0.0).size(20.0, 20.0));
        let mut child = cx.retype::<()>();
        child.push_overlay(el().key("inner-ov").absolute(30.0, 0.0).size(20.0, 20.0));
        cx.absorb(child);
        el().key("body").w_full().h_full()
    }

    let mut rt = Runtime::new((), view, (200.0, 100.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let keys: Vec<_> = rt
        .elements()
        .into_iter()
        .filter_map(|e| e.key)
        .filter(|k| k == "outer-ov" || k == "inner-ov")
        .collect();
    assert_eq!(keys, vec!["outer-ov", "inner-ov"]);
}
