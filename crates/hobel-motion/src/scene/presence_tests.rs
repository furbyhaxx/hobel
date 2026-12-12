use super::*;

#[test]
fn changing_an_active_entrance_to_immediate_lands_only_presence() {
    let mut scene = Scene::new();
    let id = NodeId(1);
    scene.insert(id, NodeSpec::new(Rect::new(0.0, 0.0, 80.0, 40.0)), Mount::Animated);
    scene.animate(id, prop::OPACITY, 0.5, Spring::SMOOTH);
    scene.frame_at(0.025);

    let incoming = scene.get(id, prop::PRESENCE).unwrap();
    assert!(incoming > 0.0 && incoming < 1.0);
    scene.set_transition(id, Transition::scale(0.95));
    assert_eq!(scene.get(id, prop::PRESENCE), Some(incoming));

    scene.set_transition(id, Transition::none());
    assert_eq!(scene.get(id, prop::PRESENCE), Some(1.0));
    assert!(scene.store().is_animating(id, prop::OPACITY));
}

#[test]
fn a_child_under_a_removed_parent_roots_instead_of_panicking() {
    let mut scene = Scene::new();
    let gone = NodeId(7);
    scene.insert(gone, NodeSpec::new(Rect::new(0.0, 0.0, 10.0, 10.0)), Mount::Initial);
    scene.unmount(gone);
    assert!(scene.slot(gone).is_none(), "the parent is gone from the scene");
    let child = NodeId(8);
    scene.insert(child, NodeSpec::new(Rect::new(0.0, 0.0, 5.0, 5.0)).parent(gone), Mount::Initial);
    let i = scene.slot(child).expect("the child still mounts");
    assert!(scene.nodes[i].alive);
    assert_eq!(scene.nodes[i].parent, NONE, "a stale parent id roots the node");
}
