use super::*;
use crate::NavigationItem;
use hobel::{Cx, El, Env, Runtime};

#[test]
fn reduced_motion_removes_presence_transitions_for_each_role() {
    let mut theme = FluentTheme::standard(true, false);
    let roles = [
        FluentTransition::Overlay,
        FluentTransition::Drawer(Edge::Trailing),
        FluentTransition::Disclosure,
    ];
    for role in roles {
        assert_eq!(theme.transition(role).insertion.opacity, 0.0);
    }
    assert_ne!(theme.selection_motion(), Spring::NONE);
    assert_ne!(theme.page_motion(), Spring::NONE);
    theme.reduced_motion = true;
    for role in roles {
        assert_eq!(theme.transition(role).insertion.opacity, 1.0);
    }
    assert_eq!(theme.selection_motion(), Spring::NONE);
    assert_eq!(theme.page_motion(), Spring::NONE);
}

#[test]
fn navigation_selection_feedback_fades_or_lands_with_the_window_preference() {
    fn view(selected: &bool, cx: &mut Cx<bool>) -> El {
        let theme = FluentTheme::for_window(cx);
        NavigationItem::new("notebook", "Notebook", &hobel_icons::ARCHIVE)
            .current(*selected)
            .build(&theme, |state: &mut bool, _| *state = true)
    }
    let indicator_alpha = |app: &Runtime<bool>| {
        app.elements()
            .iter()
            .find(|element| element.key.as_deref() == Some("indicator"))
            .unwrap()
            .fill
            .a
    };

    for reduced in [false, true] {
        let mut app = Runtime::new(false, view, (200.0, 80.0), Env::new(true, 1.0));
        app.set_system_reduced_motion(reduced);
        app.frame(0.0);
        assert_eq!(indicator_alpha(&app), 0.0);
        app.update(|selected, _| *selected = true);
        app.frame(0.016);
        if reduced {
            assert_eq!(indicator_alpha(&app), 1.0);
        } else {
            assert!(indicator_alpha(&app) < 1.0);
        }
        for _ in 0..60 {
            app.frame(0.016);
        }
        assert_eq!(indicator_alpha(&app), 1.0);
    }
}
