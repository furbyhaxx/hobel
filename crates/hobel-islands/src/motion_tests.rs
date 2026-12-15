use super::*;

#[test]
fn panels_enter_from_their_respective_edges() {
    let theme = IslandsTheme::default();
    for (role, edge) in [
        (IslandsTransition::Sheet, Edge::Bottom),
        (IslandsTransition::Drawer, Edge::Leading),
    ] {
        let slide = theme.transition(role);
        let expected = Transition::move_edge(edge);
        assert_eq!(
            slide.insertion.offset_fraction,
            expected.insertion.offset_fraction
        );
        assert_eq!(
            slide.removal.offset_fraction,
            expected.removal.offset_fraction
        );
        assert_eq!(slide.insertion.opacity, 0.);
        assert!(slide.removal.opacity_window.1 < 1.);
    }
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
