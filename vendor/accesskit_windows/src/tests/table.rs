// Licensed under the Apache License, Version 2.0 or the MIT license.

use accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Role, TreeId, TreeInfo,
    TreeUpdate,
};
use windows::{Win32::UI::Accessibility::*, core::Result};

fn named(role: Role, label: &str, children: &[u64]) -> Node {
    let mut node = Node::new(role);
    node.set_label(label);
    node.set_children(children.iter().copied().map(NodeId).collect::<Vec<_>>());
    node
}

struct Activation;

impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let root = named(Role::Window, "Window", &[1, 5]);
        let mut grid = named(Role::Grid, "Grid", &[2, 3]);
        grid.set_row_count(10000);
        grid.set_column_count(2);
        let mut grid_header = named(Role::ColumnHeader, "Grid heading", &[]);
        grid_header.set_column_index(1);
        let mut grid_row = named(Role::Row, "Grid row", &[9, 4]);
        grid_row.set_row_index(713);
        let mut row_header = named(Role::RowHeader, "Grid row heading", &[]);
        row_header.set_column_index(0);
        let mut grid_cell = named(Role::GridCell, "Grid value", &[]);
        grid_cell.set_column_index(1);

        let mut table = named(Role::Table, "Table", &[6, 7]);
        table.set_row_count(1);
        table.set_column_count(1);
        let mut table_header = named(Role::ColumnHeader, "Table heading", &[]);
        table_header.set_column_index(0);
        let mut table_row = named(Role::Row, "Table row", &[8]);
        table_row.set_row_index(0);
        let mut table_cell = named(Role::Cell, "Table value", &[]);
        table_cell.set_column_index(0);
        Some(TreeUpdate {
            nodes: vec![
                (NodeId(0), root),
                (NodeId(1), grid),
                (NodeId(2), grid_header),
                (NodeId(3), grid_row),
                (NodeId(4), grid_cell),
                (NodeId(5), table),
                (NodeId(6), table_header),
                (NodeId(7), table_row),
                (NodeId(8), table_cell),
                (NodeId(9), row_header),
            ],
            tree: Some(TreeInfo::new(NodeId(0))),
            tree_id: TreeId::ROOT,
            focus: NodeId(0),
        })
    }
}

struct Actions;
impl ActionHandler for Actions {
    fn do_action(&mut self, _: ActionRequest) {}
}

#[test]
fn uia_returns_the_correct_headers_for_grid_and_table_cells() -> Result<()> {
    super::scope("Table header test", Activation, Actions, |scope| {
        let root = unsafe { scope.uia.ElementFromHandle(scope.window.0) }?;
        let condition = unsafe { scope.uia.CreateTrueCondition() }?;
        let elements = unsafe { root.FindAll(TreeScope_Descendants, &condition) }?;
        let find = |name: &str| -> Result<IUIAutomationElement> {
            for index in 0..unsafe { elements.Length() }? {
                let element = unsafe { elements.GetElement(index) }?;
                if unsafe { element.CurrentName() }?.to_string() == name {
                    return Ok(element);
                }
            }
            panic!("missing element {name}");
        };
        for (table_name, cell_name, heading) in [
            ("Grid", "Grid value", "Grid heading"),
            ("Table", "Table value", "Table heading"),
        ] {
            let table: IUIAutomationTablePattern =
                unsafe { find(table_name)?.GetCurrentPatternAs(UIA_TablePatternId) }?;
            assert_eq!(
                unsafe { table.CurrentRowOrColumnMajor() }?,
                RowOrColumnMajor_Indeterminate
            );
            let headers = unsafe { table.GetCurrentColumnHeaders() }?;
            assert_eq!(unsafe { headers.Length() }?, 1);
            assert_eq!(
                unsafe { headers.GetElement(0)?.CurrentName() }?.to_string(),
                heading
            );
            let cell: IUIAutomationTableItemPattern =
                unsafe { find(cell_name)?.GetCurrentPatternAs(UIA_TableItemPatternId) }?;
            let headers = unsafe { cell.GetCurrentColumnHeaderItems() }?;
            assert_eq!(unsafe { headers.Length() }?, 1);
            assert_eq!(
                unsafe { headers.GetElement(0)?.CurrentName() }?.to_string(),
                heading
            );
        }
        let grid: IUIAutomationTablePattern =
            unsafe { find("Grid")?.GetCurrentPatternAs(UIA_TablePatternId) }?;
        let rows = unsafe { grid.GetCurrentRowHeaders() }?;
        assert_eq!(unsafe { rows.Length() }?, 1);
        assert_eq!(
            unsafe { rows.GetElement(0)?.CurrentName() }?.to_string(),
            "Grid row heading"
        );
        let cell: IUIAutomationTableItemPattern =
            unsafe { find("Grid value")?.GetCurrentPatternAs(UIA_TableItemPatternId) }?;
        let rows = unsafe { cell.GetCurrentRowHeaderItems() }?;
        assert_eq!(unsafe { rows.Length() }?, 1);
        assert_eq!(
            unsafe { rows.GetElement(0)?.CurrentName() }?.to_string(),
            "Grid row heading"
        );
        Ok(())
    })
}
