use super::*;

#[test]
fn panels_enter_from_their_respective_edges() {
    let theme = IslandsTheme::default();
    assert_eq!(
        theme.transition(IslandsTransition::Sheet),
        Transition::move_edge(Edge::Bottom)
    );
    assert_eq!(
        theme.transition(IslandsTransition::Drawer),
        Transition::move_edge(Edge::Leading)
    );
    for role in [
        IslandsTransition::Overlay,
        IslandsTransition::Drawer,
        IslandsTransition::Sheet,
        IslandsTransition::DockMorph,
        IslandsTransition::SplitReflow,
    ] {
        assert_ne!(theme.spring(role), Spring::NONE);
        assert_ne!(theme.animation(role), Anim::INSTANT);
        assert_ne!(theme.transition(role), Transition::none());
    }
}
