use super::*;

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
    theme.reduced_motion = true;
    for role in roles {
        assert_eq!(theme.transition(role).insertion.opacity, 1.0);
    }
}
