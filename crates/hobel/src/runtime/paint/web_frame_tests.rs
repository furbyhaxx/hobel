use crate::{Align, Color, Cx, El, Env, Runtime, ScrollSpec, Side, WebFrameState, col, el};

const PAGE: &str = "https://preview.example.com/p/home.html";

fn env() -> Env {
    Env::new(true, 1.0)
}

fn states<S>(rt: &Runtime<S>) -> Vec<WebFrameState> {
    rt.web_frames().iter().map(|d| d.state).collect()
}

#[test]
fn scroll_moves_and_clips_the_frame_and_keeps_it_loaded_out_of_view() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col()
            .size(200.0, 100.0)
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .w_full()
                    .child(el().key("head").size(200.0, 60.0))
                    .child(
                        el().key("page")
                            .size(160.0, 80.0)
                            .fill(Color::WHITE)
                            .web_frame(PAGE),
                    )
                    .child(el().key("tail").size(200.0, 300.0)),
            )
    }

    let mut rt = Runtime::new((), view, (200.0, 100.0), env());
    rt.frame(0.0);
    let d = &rt.web_frames()[0];
    let id = d.id;
    assert_eq!(d.state, WebFrameState::Shown);
    assert_eq!(d.rect, [0.0, 60.0, 160.0, 80.0]);
    assert_eq!(
        d.clip,
        Some([0.0, 60.0, 160.0, 40.0]),
        "the scroll viewport cuts the page's foot"
    );

    rt.wheel(50.0, 50.0, -50.0);
    rt.frame(0.016);
    let d = &rt.web_frames()[0];
    assert_eq!(
        d.id, id,
        "the frame keeps its identity, so its page doesn't reload"
    );
    assert_eq!(
        d.clip, None,
        "a frame wholly inside the viewport is not cut"
    );
    assert_eq!(
        d.rect,
        [0.0, 10.0, 160.0, 80.0],
        "the frame follows the scroll"
    );

    rt.wheel(50.0, 50.0, -200.0);
    rt.frame(0.032);
    assert_eq!(
        rt.web_frames().len(),
        1,
        "scrolled out of sight, the frame stays mounted"
    );
    let d = &rt.web_frames()[0];
    assert_eq!((d.id, d.state), (id, WebFrameState::OutOfView));
    assert_eq!(
        d.rect,
        [0.0, 10.0, 160.0, 80.0],
        "it keeps the box it last showed in"
    );

    rt.wheel(50.0, 50.0, 400.0);
    rt.frame(0.048);
    assert_eq!(states(&rt), [WebFrameState::Shown]);
    assert_eq!(rt.web_frames()[0].rect, [0.0, 60.0, 160.0, 80.0]);
}

#[test]
fn an_overlay_above_the_frame_covers_it_until_it_closes() {
    struct State {
        open: bool,
        anchor: &'static str,
    }
    fn view(s: &State, _: &mut Cx<State>) -> El {
        let page = el()
            .key("page")
            .absolute(0.0, 40.0)
            .size(300.0, 200.0)
            .web_frame(PAGE);
        let near = el().key("near").absolute(0.0, 0.0).size(80.0, 30.0);
        let far = el().key("far").absolute(400.0, 300.0).size(80.0, 30.0);
        let root = el().size(600.0, 400.0).child(near).child(far).child(page);
        if !s.open {
            return root;
        }
        root.child(
            el().key("popover")
                .anchored(s.anchor, Side::Bottom, Align::Start, 4.0)
                .size(120.0, 60.0)
                .fill(Color::WHITE),
        )
    }

    let mut rt = Runtime::new(
        State {
            open: false,
            anchor: "near",
        },
        view,
        (600.0, 400.0),
        env(),
    );
    rt.frame(0.0);
    assert_eq!(states(&rt), [WebFrameState::Shown]);

    rt.update(|s, _| s.open = true);
    rt.frame(0.016);
    rt.frame(0.5);
    assert_eq!(
        states(&rt),
        [WebFrameState::Covered],
        "a popover over the page hides it"
    );

    rt.update(|s, _| s.anchor = "far");
    rt.frame(0.6);
    rt.frame(1.0);
    assert_eq!(
        states(&rt),
        [WebFrameState::Shown],
        "a popover away from the page leaves it shown"
    );

    rt.update(|s, _| {
        s.anchor = "near";
        s.open = false;
    });
    for t in 1..60 {
        rt.frame(1.0 + f64::from(t) * 0.05);
    }
    assert_eq!(
        states(&rt),
        [WebFrameState::Shown],
        "closing the popover shows the page again"
    );
}

#[test]
fn a_dialog_scrim_covers_the_frame_and_a_partial_strip_does_not() {
    struct State {
        scrim: bool,
    }
    fn view(s: &State, _: &mut Cx<State>) -> El {
        let page = el()
            .key("page")
            .absolute(20.0, 20.0)
            .size(200.0, 200.0)
            .web_frame(PAGE);
        let strip = el()
            .key("bar")
            .absolute(212.0, 20.0)
            .size(8.0, 200.0)
            .fill(Color::BLACK);
        let root = el().size(400.0, 300.0).child(page).child(strip);
        if !s.scrim {
            return root;
        }
        root.child(
            el().key("scrim")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .fill(Color::BLACK.alpha(0.4)),
        )
    }

    let mut rt = Runtime::new(State { scrim: false }, view, (400.0, 300.0), env());
    rt.frame(0.0);
    assert_eq!(
        states(&rt),
        [WebFrameState::Shown],
        "an overlapping strip (a scroll bar) doesn't hide the page"
    );

    rt.update(|s, _| s.scrim = true);
    rt.frame(0.016);
    rt.frame(0.5);
    assert_eq!(states(&rt), [WebFrameState::Covered]);
}

#[test]
fn a_modal_elsewhere_makes_the_frame_inert_and_one_around_it_does_not() {
    struct State {
        modal_elsewhere: bool,
    }
    fn view(s: &State, _: &mut Cx<State>) -> El {
        let page = el().key("page").size(200.0, 150.0).web_frame(PAGE);
        let mut root = el().size(400.0, 300.0);
        root = if s.modal_elsewhere {
            root.child(page).child(
                el().key("sheet")
                    .absolute(250.0, 0.0)
                    .size(100.0, 100.0)
                    .fill(Color::WHITE)
                    .modal(true, |s: &mut State| s.modal_elsewhere = false),
            )
        } else {
            root.child(
                el().key("dialog")
                    .size(300.0, 200.0)
                    .modal(true, |_: &mut State| {})
                    .child(page),
            )
        };
        root
    }

    let mut rt = Runtime::new(
        State {
            modal_elsewhere: true,
        },
        view,
        (400.0, 300.0),
        env(),
    );
    rt.frame(0.0);
    rt.frame(0.5);
    assert_eq!(
        states(&rt),
        [WebFrameState::Inert],
        "the page shows but the pointer goes to the app"
    );

    rt.update(|s, _| s.modal_elsewhere = false);
    rt.frame(0.6);
    rt.frame(1.5);
    assert_eq!(
        states(&rt),
        [WebFrameState::Shown],
        "inside the open modal the page takes input"
    );
}

#[test]
fn unmounting_the_element_removes_the_frame_and_bad_urls_never_mount() {
    struct State {
        url: Option<&'static str>,
    }
    fn view(s: &State, _: &mut Cx<State>) -> El {
        let root = el().size(200.0, 200.0);
        match s.url {
            Some(url) => root.child(el().key("page").size(100.0, 100.0).web_frame(url)),
            None => root,
        }
    }

    let mut rt = Runtime::new(State { url: Some(PAGE) }, view, (200.0, 200.0), env());
    rt.frame(0.0);
    assert_eq!(rt.web_frames().len(), 1);
    assert_eq!(rt.web_frames()[0].sandbox, crate::WebFrameSandbox::STRICT);

    rt.update(|s, _| s.url = None);
    for t in 1..60 {
        rt.frame(f64::from(t) * 0.05);
    }
    assert!(rt.web_frames().is_empty());

    for bad in [
        "javascript:alert(1)",
        "data:text/html,<p>x</p>",
        "//evil.example.com/",
        "file:///etc/passwd",
    ] {
        rt.update(|s, _| s.url = Some(bad));
        rt.frame(10.0);
        assert!(rt.web_frames().is_empty(), "{bad} must not load");
    }
}
