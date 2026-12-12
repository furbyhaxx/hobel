//! Test accessible imagery, wrapped links and carousel input against the runtime tree.

use std::sync::Arc;

use hobel::accesskit::{Action, Live, Role};
use hobel::{Cx, Direction, El, Env, ImageCache, Key, KeyEvent, Runtime, col};
use hobel_fluent::{
    Carousel, CarouselSlide, CarouselState, FluentTheme, Icon, Image, Link, Text, TextRole,
};

struct State {
    failed: hobel::Image,
    carousel: CarouselState,
    activations: usize,
    activated_link: Option<[f32; 4]>,
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = FluentTheme::for_window(cx);
    let slides = Carousel::new("slides", "Trail images")
        .direction(Direction::Rtl)
        .rotation_every(0.3)
        .slide(CarouselSlide::new("first", "Riverbank", || {
            Text::new("Riverbank", TextRole::Body).build(&t)
        }))
        .slide(CarouselSlide::new("second", "Forest", || {
            Text::new("Forest", TextRole::Body).build(&t)
        }))
        .slide(CarouselSlide::new("third", "Dunes", || {
            Text::new("Dunes", TextRole::Body).build(&t)
        }))
        .build(&s.carousel, cx, &t, |s: &mut State| &mut s.carousel);
    let link = Link::new(
        "wrapped-link",
        "Review the field note and the detailed directions for the river walk",
    )
    .build(&t, |s: &mut State, tx| s.activated_link = tx.link_rect())
    .key("wrap-target");
    col()
        .w_full()
        .h_full()
        .gap(8.0)
        .child(slides)
        .child(
            Image::new(Some(&s.failed), 54.0)
                .alt("River sketch could not be displayed")
                .fallback(Text::new("Preview unavailable", TextRole::Body).build(&t))
                .build(&t)
                .key("meaningful"),
        )
        .child(
            Icon::new(&hobel_icons::IMAGE, 16.0)
                .build(&t)
                .key("hidden-mark"),
        )
        .child(Icon::new(&hobel_icons::BOOK, 18.0).button(
            "command",
            "Open notebook",
            &t,
            |s: &mut State, _| s.activations += 1,
        ))
        .child(col().w(180.0).child(link))
}

fn mount() -> Runtime<State> {
    let cache = ImageCache::new(Arc::new(|| {}));
    let failed = cache.load(&b"missing cover data"[..]);
    assert!(failed.wait().is_err());
    let mut rt = Runtime::new(
        State {
            failed,
            carousel: CarouselState::default(),
            activations: 0,
            activated_link: None,
        },
        view,
        (370.0, 570.0),
        Env::new(true, 1.0),
    );
    rt.poll = Some(|s: &mut State, now, tx| s.carousel.poll(now, 3, tx));
    rt.set_tab_visits_controls(true);
    rt.frame(0.0);
    rt
}

fn frames(rt: &mut Runtime<State>, n: usize) {
    for _ in 0..n {
        rt.frame(1.0 / 60.0);
    }
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Default::default(),
    });
    frames(rt, 1);
}

fn position(rt: &Runtime<State>) -> usize {
    rt.state.carousel.selected(3)
}

#[test]
fn failed_image_keeps_alt_text_and_icon_commands_have_one_name() {
    let mut rt = mount();
    let tree = rt.accessibility_tree();
    let (_, pic) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("meaningful"))
        .expect("image");
    assert_eq!(pic.role(), Role::Image);
    assert_eq!(pic.label(), Some("River sketch could not be displayed"));
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Preview unavailable"))
    );
    assert!(
        !tree
            .nodes
            .iter()
            .any(|(_, n)| n.author_id() == Some("hidden-mark"))
    );
    let (_, command) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("command"))
        .expect("icon command");
    assert_eq!(command.label(), Some("Open notebook"));
    assert_eq!(command.role(), Role::Button);
    assert!(rt.accessibility_action("command", Action::Click, None));
    frames(&mut rt, 1);
    assert_eq!(rt.state.activations, 1);
}

#[test]
fn an_rtl_arrow_wraps_and_announces_the_slide_position() {
    let mut rt = mount();
    rt.update(|_, tx| tx.focus("slides-prev", true));
    frames(&mut rt, 1);
    key(&mut rt, Key::Right);
    assert_eq!(position(&rt), 2);
    assert!(
        rt.accessibility_tree()
            .nodes
            .iter()
            .any(|(_, n)| { n.live() == Some(Live::Polite) && n.label() == Some("Dunes, 3 of 3") })
    );
    key(&mut rt, Key::Left);
    assert_eq!(position(&rt), 0);
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("slides-prev") && e.focused)
    );
}

#[test]
fn hover_focus_and_reduced_motion_each_stop_rotation() {
    let mut rt = mount();
    rt.update(|s, tx| s.carousel.play(0.3, tx));
    frames(&mut rt, 25);
    assert_eq!(position(&rt), 1);
    rt.settle_all();
    frames(&mut rt, 1);
    let [x, y, w, h] = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("slides-prev"))
        .expect("previous")
        .rect;
    rt.pointer_move(x + w * 0.5, y + h * 0.5);
    frames(&mut rt, 28);
    assert_eq!(position(&rt), 1);
    assert!(!rt.state.carousel.playing());
    rt.pointer_leave();
    rt.update(|s, tx| s.carousel.play(0.3, tx));
    rt.update(|_, tx| tx.focus("slides-next", true));
    frames(&mut rt, 27);
    assert!(!rt.state.carousel.playing());
    assert_eq!(position(&rt), 1);
    rt.update(|s, tx| s.carousel.play(0.3, tx));
    assert!(rt.state.carousel.playing());
    rt.set_system_reduced_motion(true);
    frames(&mut rt, 25);
    assert!(!rt.state.carousel.playing());
    rt.update(|s, tx| s.carousel.play(0.3, tx));
    assert!(!rt.state.carousel.playing());
    assert_eq!(position(&rt), 1);
}

#[test]
fn a_wrapped_link_enters_tab_order_and_reports_activation_geometry() {
    let mut rt = mount();
    let wrapped = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("wrap-target"))
        .expect("wrapped link element");
    assert!(wrapped.rect[3] > 20.0, "text should wrap");
    rt.update(|_, tx| tx.focus("command", true));
    frames(&mut rt, 1);
    key(&mut rt, Key::Tab);
    let tree = rt.accessibility_tree();
    assert!(
        tree.nodes
            .iter()
            .any(|(id, n)| n.role() == Role::Link && *id == tree.focus)
    );
    key(&mut rt, Key::Enter);
    let first_line = rt.state.activated_link.expect("link handler");
    assert!(first_line[2] <= 180.0 && first_line[3] <= 24.0);
    assert_eq!(rt.state.activations, 0);
}
