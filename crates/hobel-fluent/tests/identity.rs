//! Verify avatar fallback, spoken identity, and keyboard overflow.

use std::sync::Arc;

use hobel::accesskit::Role;
use hobel::{Cx, El, Env, Image, ImageCache, Key, KeyEvent, Pixels, Runtime, col};
use hobel_fluent::{Avatar, AvatarGroup, FluentTheme, Persona, Presence, PresenceKind};

struct State {
    open: bool,
    selected: String,
    photo: Pixels,
    failed: Image,
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let theme = FluentTheme::for_window(cx);
    let kit = theme.kit(cx.system_dark());
    let mut layer = Vec::new();
    let group = AvatarGroup::new("colleagues", "Colleagues", "More colleagues")
        .max_visible(3)
        .open(s.open)
        .item("first", Avatar::new("Noor"))
        .item("second", Avatar::new("Zoë Kowalska"))
        .item("third", Avatar::new("王 小雨"))
        .item("fourth", Avatar::new("Amara Nwosu"))
        .build(
            cx,
            &theme,
            &kit,
            &mut layer,
            |s, open, _| s.open = open,
            |s, id, _| s.selected = id.to_owned(),
        );
    col()
        .w_full()
        .h_full()
        .gap(8.0)
        .child(group)
        .child(
            Persona::new(
                Avatar::new("Ari")
                    .pixels(&s.photo)
                    .presence(Presence::new(PresenceKind::Away, "Away")),
            )
            .detail("Route editor")
            .build(&theme, &kit)
            .key("ari"),
        )
        .child(
            Avatar::new("Елена Иванова")
                .image(&s.failed)
                .build(&theme, &kit)
                .key("failed-avatar"),
        )
        .child(
            Avatar::new("Élodie")
                .build(&theme, &kit)
                .key("combined-avatar"),
        )
        .children(layer)
}

fn mount() -> Runtime<State> {
    let cache = ImageCache::new(Arc::new(|| {}));
    let failed = cache.load(&b"not an image"[..]);
    assert!(failed.wait().is_err());
    let mut rt = Runtime::new(
        State {
            open: false,
            selected: String::new(),
            photo: Pixels::new(),
            failed,
        },
        view,
        (340.0, 400.0),
        Env::new(true, 1.0),
    );
    rt.set_tab_visits_controls(true);
    rt.frame(0.0);
    rt
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Default::default(),
    });
    rt.frame(0.016);
    rt.settle_all();
    rt.frame(0.016);
}

#[test]
fn image_fallback_keeps_the_full_name_and_presence_once() {
    let mut rt = mount();
    assert_eq!(rt.state.photo.size(), (0, 0));
    for initials in ["A", "ЕИ", "É"] {
        assert!(
            rt.elements()
                .iter()
                .any(|el| el.text.as_deref() == Some(initials)),
            "missing {initials}"
        );
    }
    let tree = rt.accessibility_tree();
    let names: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(_, n)| n.label() == Some("Ari"))
        .collect();
    assert_eq!(names.len(), 1);
    assert_eq!(names[0].1.description(), Some("Route editor, Away"));
    let (_, failed) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("failed-avatar"))
        .expect("fallback image");
    assert_eq!(failed.label(), Some("Елена Иванова"));
    assert_eq!(failed.role(), Role::Image);
    rt.state.photo.set(2, 2, vec![255; 16]);
    rt.frame(0.016);
    assert_eq!(rt.state.photo.size(), (2, 2));
    assert!(
        rt.accessibility_tree()
            .nodes
            .iter()
            .any(|(_, n)| n.label() == Some("Ari"))
    );
}

#[test]
fn keyboard_overflow_selects_an_undisplayed_person_and_restores_focus() {
    let mut rt = mount();
    key(&mut rt, Key::Tab);
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("colleagues-more") && e.focused)
    );
    key(&mut rt, Key::Enter);
    assert!(rt.state.open);
    let tree = rt.accessibility_tree();
    assert!(
        tree.nodes
            .iter()
            .any(|(_, n)| n.label() == Some("王 小雨") && n.role() == Role::MenuItem)
    );
    key(&mut rt, Key::Enter);
    assert!(!rt.state.open);
    assert_eq!(rt.state.selected, "third");
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("colleagues-more") && e.focused)
    );
}
