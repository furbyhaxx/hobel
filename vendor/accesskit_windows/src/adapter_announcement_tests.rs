use super::*;
use accesskit::ActionRequest;

struct Actions;

impl ActionHandler for Actions {
    fn do_action(&mut self, _: ActionRequest) {}
}

fn status(id: &'static str, name: &str) -> Node {
    let mut node = Node::new(Role::Status);
    node.set_author_id(id);
    node.set_live(Live::Polite);
    node.set_label(name);
    node
}

#[test]
fn speech_only_region_queues_one_notification() {
    let root_id = NodeId(0);
    let announcement_id = NodeId(1);
    let visible_status_id = NodeId(2);
    let mut root = Node::new(Role::Window);
    root.set_children(vec![announcement_id, visible_status_id]);
    let initial = TreeUpdate {
        nodes: vec![
            (root_id, root),
            (announcement_id, status("announcer", "Finding notes")),
            (visible_status_id, status("visible", "Finding notes")),
        ],
        tree: Some(TreeInfo::new(root_id)),
        tree_id: TreeId::ROOT,
        focus: root_id,
    };
    let context = Context::new(
        HWND::default().into(),
        Tree::new(initial, true),
        Arc::new(ActionHandlerWrapper::new(Actions)),
        false,
    );
    let update = TreeUpdate {
        nodes: vec![
            (announcement_id, status("announcer", "Summary ready")),
            (visible_status_id, status("visible", "Summary ready")),
        ],
        tree: None,
        tree_id: TreeId::ROOT,
        focus: root_id,
    };
    let mut handler = AdapterChangeHandler::new(&context, Some("announcer"));
    context
        .tree
        .write()
        .unwrap()
        .update_and_process_changes(update, &mut handler);
    assert_eq!(
        handler.queue.iter().filter(|event| {
            matches!(event, QueuedEvent::Simple { event_id, .. } if *event_id == UIA_LiveRegionChangedEventId)
        }).count(),
        1,
    );
    assert_eq!(
        handler
            .queue
            .iter()
            .filter(|event| matches!(event, QueuedEvent::Announcement { .. }))
            .count(),
        1,
    );
    assert_eq!(
        handler.queue.iter().filter(|event| {
            matches!(event, QueuedEvent::PropertyChanged { property_id, .. } if *property_id == UIA_NamePropertyId)
        }).count(),
        1,
    );
}
