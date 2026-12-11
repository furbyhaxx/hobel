---
document:
  type: "backlog-item"
  id: "B-0020"
  title: "Expose Fluent Table and DataGrid over Kit Table"
  description: "Give Fluent apps reusable read-only tables and interactive virtualized grids."
  status: "open"
  revision: 1
  created_at: "2026-12-11T08:09:02+01:00"
  updated_at: "2026-12-11T08:09:02+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 1
      reason: "Track a gap found in the Fluent 2 audit"
      changes: ["Added implementation scope and acceptance criteria"]
  kind: "feature"
  priority: "P2"
  scope: ["crates/hobel-fluent/**","crates/hobel-kit/**"]
---

# Expose Fluent Table and DataGrid over Kit Table

See [PLAN-0006](../plans/0006-fluent-follow-up/plan.md#slice-1--table-and-datagrid) for sequence and verification.

## Current behavior

Kit `Table` already owns row virtualization, a sticky header, sortable and resizable columns, selection and row-based keyboard movement. Fluent collections currently style rows and file-drop surfaces. [Kit table](../../crates/hobel-kit/src/containers/table.rs#L1) · [Fluent collections](../../crates/hobel-fluent/src/collections.rs#L1)

## Target behavior

- Build Fluent table styling on Kit's table layout and state. A read-only table presents header and cell relationships, with no grid navigation or selection. The DataGrid adds keyboard navigation, sorting and optional single or multiple row selection.
- Use stable row and column IDs. Callers own the data and sort order. Use Kit's selection state and callbacks for app effects. Preserve the active item on a sort or reorder when its ID is present and choose a deterministic fallback when it is removed.
- Map hover, focus, sort indicators and selected backgrounds to Fluent roles. Pin the header while scrolling vertically. At narrow widths allow horizontal scrolling within the table surface and retain keyboard access to every column.
- Keep virtualization, stable focus and generic semantics in Kit or Hobel. Use existing Fluent theme conversion for the first release. Row editing and column reordering sit outside this slice.

## Acceptance

- Show static table and interactive DataGrid in Field Notes. Walk sorting in both directions, selection and clearing, arrow navigation between cells, entering and leaving the grid with Tab, and revealing an offscreen active cell. Verify behavior with empty data and columns narrower than their labels.
- Assert exposed table/grid and header/cell roles, sort direction, selected state and logical row/column indices for virtual rows. Confirm header, sort and selection announcements on Windows.
- Use synthetic data with at least 10,000 rows. Assert that the number of built rows stays tied to viewport plus overscan and that a row retains identity through sorting and remounting. Reuse `crates/hobel-kit/tests/integration/table.rs`.

Microsoft's React package presents Table primitives and a higher-level DataGrid with built-in interactive features. [Fluent Table and DataGrid](https://github.com/microsoft/fluentui/blob/master/packages/react-components/react-table/library/README.md)
