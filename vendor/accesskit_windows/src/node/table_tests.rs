use accesskit::{Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
use accesskit_consumer::{NodeRef, Tree};

use super::{headers, matching_headers};

fn node(role: Role, key: &str, children: &[u64]) -> Node {
    let mut node = Node::new(role);
    node.set_author_id(key);
    node.set_children(children.iter().copied().map(NodeId).collect::<Vec<_>>());
    node
}

fn find<'a>(node: NodeRef<'a>, key: &str) -> Option<NodeRef<'a>> {
    if node.author_id() == Some(key) {
        return Some(node);
    }
    node.children().find_map(|child| find(child, key))
}

fn fixture(reordered: bool) -> Tree {
    let mut grid = node(Role::Grid, "grid", &[1, 4, 8]);
    grid.set_row_count(10000);
    grid.set_column_count(4);
    let group = node(Role::Row, "headings", &[2, 3, 10]);
    let mut first = node(Role::ColumnHeader, "first", &[]);
    first.set_column_index(if reordered { 2 } else { 0 });
    let mut spanning = node(Role::ColumnHeader, "spanning", &[]);
    spanning.set_column_index(if reordered { 0 } else { 1 });
    spanning.set_column_span(2);
    let unindexed = node(Role::ColumnHeader, "unindexed", &[]);
    let mut row = node(Role::Row, "row", &[5, 6, 7]);
    row.set_row_index(if reordered { 42 } else { 713 });
    let mut row_header = node(Role::RowHeader, "row-header", &[]);
    row_header.set_column_index(0);
    let mut cell = node(Role::GridCell, "cell", &[]);
    cell.set_column_index(2);
    let mut other = node(Role::GridCell, "other", &[]);
    other.set_column_index(3);
    let nested = node(Role::Grid, "nested", &[9]);
    let mut nested_header = node(Role::ColumnHeader, "nested-header", &[]);
    nested_header.set_column_index(2);
    Tree::new(
        TreeUpdate {
            nodes: vec![
                (NodeId(0), grid),
                (NodeId(1), group),
                (NodeId(2), first),
                (NodeId(3), spanning),
                (NodeId(4), row),
                (NodeId(5), row_header),
                (NodeId(6), cell),
                (NodeId(7), other),
                (NodeId(8), nested),
                (NodeId(9), nested_header),
                (NodeId(10), unindexed),
            ],
            tree: Some(TreeInfo::new(NodeId(0))),
            tree_id: TreeId::ROOT,
            focus: NodeId(0),
        },
        false,
    )
}

#[test]
fn headers_follow_logical_indices_and_spans_without_crossing_tables() {
    let tree = fixture(false);
    let root = tree.state().root();
    let named = |nodes: Vec<NodeRef<'_>>| {
        nodes
            .into_iter()
            .map(|node| node.author_id().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let mut columns = Vec::new();
    headers(&root, Role::ColumnHeader, &mut columns);
    assert_eq!(named(columns), ["first", "spanning", "unindexed"]);

    let cell = find(root.clone(), "cell").unwrap();
    assert_eq!(
        named(matching_headers(&cell, Role::ColumnHeader)),
        ["spanning"]
    );
    assert_eq!(
        named(matching_headers(&cell, Role::RowHeader)),
        ["row-header"]
    );
    let other = find(root, "other").unwrap();
    assert!(matching_headers(&other, Role::ColumnHeader).is_empty());
    assert_eq!(
        named(matching_headers(&other, Role::RowHeader)),
        ["row-header"]
    );
}

#[test]
fn remounted_row_uses_current_column_positions() {
    let tree = fixture(true);
    let cell = find(tree.state().root(), "cell").unwrap();
    let columns = matching_headers(&cell, Role::ColumnHeader);
    assert_eq!(columns.len(), 1);
    assert_eq!(columns[0].author_id(), Some("first"));
    let rows = matching_headers(&cell, Role::RowHeader);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].author_id(), Some("row-header"));
}
