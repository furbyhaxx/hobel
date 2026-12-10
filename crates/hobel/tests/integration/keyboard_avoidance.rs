use hobel::{col, el, text_input, Cx, El, Env, Ime, Runtime, TextEdit, TextStyle};

fn composer(draft: &TextEdit) -> El {
    col().key("app").w_full().h_full().justify_end().child(
        text_input(draft, TextStyle::new(14.0, 400.0))
            .key("composer")
            .w_full()
            .h(44.0)
            .on_edit(|draft: &mut TextEdit| draft),
    )
}

fn rect<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap()
        .rect
}

fn bottom([_, y, _, h]: [f32; 4]) -> f32 {
    y + h
}

#[test]
fn keyboard_avoids_pinned_composer_and_restores_it_on_dismissal() {
    let mut rt = Runtime::new(
        TextEdit::new(""),
        |draft: &TextEdit, _: &mut Cx<TextEdit>| composer(draft),
        (390.0, 844.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    assert_eq!(bottom(rect(&rt, "composer")), 844.0);
    assert_eq!(rt.elements()[0].path, "app");
    let (x, y) = rt.find("composer").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    rt.set_keyboard_inset(300.0);
    rt.frame(0.0);
    assert_eq!(bottom(rect(&rt, "composer")), 544.0);
    assert_eq!(rt.presented_focus_key(), Some("composer"));
    rt.ime(Ime::Commit("hello".into()));
    rt.frame(0.0);
    assert_eq!(rt.state.text, "hello");

    rt.set_keyboard_inset(0.0);
    rt.frame(0.0);
    assert_eq!(bottom(rect(&rt, "composer")), 844.0);
    assert_eq!(rt.elements()[0].path, "app");
    assert_eq!(rt.presented_focus_key(), Some("composer"));
}

#[test]
fn keyboard_inset_read_in_absorbed_context_keeps_manual_padding() {
    let mut rt = Runtime::new(
        TextEdit::new(""),
        |draft: &TextEdit, cx: &mut Cx<TextEdit>| {
            let child = cx.retype::<()>();
            let bottom = child.safe_area()[2].max(child.keyboard_inset());
            cx.absorb(child);
            composer(draft).pb(bottom)
        },
        (390.0, 844.0),
        Env::new(true, 1.0),
    );
    rt.set_safe_area([0.0, 0.0, 24.0, 0.0]);
    rt.frame(0.0);
    assert_eq!(bottom(rect(&rt, "composer")), 820.0);

    rt.set_keyboard_inset(300.0);
    rt.frame(0.0);
    assert_eq!(bottom(rect(&rt, "composer")), 544.0);
    assert_eq!(rt.elements()[0].path, "app");
}

#[test]
fn keyboard_avoids_zoomed_app_content_but_not_the_overlay_scrim() {
    let mut rt = Runtime::new(
        TextEdit::new(""),
        |draft: &TextEdit, cx: &mut Cx<TextEdit>| {
            cx.zoom(2.0);
            cx.push_overlay(el().key("scrim").absolute(0.0, 0.0).w_full().h_full());
            composer(draft)
        },
        (390.0, 844.0),
        Env::new(true, 1.0),
    );
    rt.set_keyboard_inset(300.0);
    rt.frame(0.0);
    assert_eq!(bottom(rt.to_window(rect(&rt, "composer"))), 544.0);
    assert_eq!(rt.to_window(rect(&rt, "scrim")), [0.0, 0.0, 390.0, 844.0]);
}

#[test]
fn keyboard_leaves_inline_overlay_at_full_height_without_doubling_insets() {
    let mut rt = Runtime::new(
        TextEdit::new(""),
        |draft: &TextEdit, _: &mut Cx<TextEdit>| {
            el().child(composer(draft))
                .child(el().key("scrim").absolute(0.0, 0.0).w_full().h_full())
                .child(
                    col()
                        .absolute(0.0, 0.0)
                        .w_full()
                        .h_full()
                        .window_inset_padding([16.0; 4])
                        .justify_end()
                        .child(el().key("footer").h(44.0)),
                )
        },
        (390.0, 844.0),
        Env::new(true, 1.0),
    );
    rt.set_keyboard_inset(300.0);
    rt.frame(0.0);
    assert_eq!(bottom(rect(&rt, "composer")), 544.0);
    assert_eq!(bottom(rect(&rt, "footer")), 528.0);
    assert_eq!(rect(&rt, "scrim"), [0.0, 0.0, 390.0, 844.0]);
}
