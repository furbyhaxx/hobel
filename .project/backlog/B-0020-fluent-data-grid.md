---
document:
  type: "backlog-item"
  id: "B-0020"
  title: "Expose Fluent Table and DataGrid over Kit Table"
  description: "Give Fluent apps reusable read-only tables and interactive virtualized grids."
  status: "open"
  revision: 2
  created_at: "2026-12-11T08:09:02+01:00"
  updated_at: "2026-12-11T13:17:33+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 2
      reason: "Update the remaining work after implementation and verification"
      changes: ["Recorded current behavior, outstanding checks and a concrete resolution"]
  kind: "feature"
  priority: "P2"
  scope: ["crates/hobel-fluent/**","crates/hobel-kit/**","crates/hobel/**","vendor/accesskit_windows/**"]
---

# Complete Fluent Table and DataGrid accessibility

[PLAN-0006](../plans/0006-fluent-follow-up/plan.md#2-table-and-datagrid-b-0020) owns the execution sequence.

## Current implementation and evidence

`crates/hobel-fluent/src/table.rs` wraps Kit `Table` for read-only tables and interactive grids. The gallery archive exercises sorting, row selection and cell navigation. Kit tests cover 10,000 rows, bounded construction and selection across sorting, unmount and remount. Native UI Automation exposes GridItem coordinates, grid Selection and row SelectionItem; the Words header exposes its columnheader ARIA role and ascending/descending sort properties. See the [verification log](../plans/0006-fluent-follow-up/evidence/verification.md).

Narrator's actual cell-header, sorting and selection announcements have not been captured. The Windows adapter implements Grid and GridItem but contains no Table or TableItem provider implementation. Microsoft specifies that the Table pattern exposes column or row headers and its cells implement TableItem. The effect on actual Narrator speech has not yet been established.

## Resolution

1. Probe the running native grid and read the platform accessibility contract to determine how a cell exposes its associated headers and whether the current UIA patterns suffice. Check both the read-only table and interactive grid, including virtualized cells, logical indices and sorted headers.
2. If the relationship is missing or incorrect, fix the generic accessibility bridge or Kit semantics at the owning layer. Add meaningful regression coverage for header association, including virtualized and reordered rows, without inventing associations for a different table or unmounted node.
3. In a foreground Windows session, record Narrator Speech Recap for focus entering cells, both sort directions, row selection and clearing. Check the empty and narrow grid and focus after sort and remount. Fix and rerun any failing behavior.

## Acceptance

- Static and interactive tables retain their distinct behavior; roles, logical coordinates, relevant header relationships, sorting and selection are available through the native provider and match the visible data.
- Narrator announces the relevant header, sort and selection changes, and the 10,000-row virtualization and stable-identity tests remain green.

References: [Fluent Table and DataGrid](https://github.com/microsoft/fluentui/blob/master/packages/react-components/react-table/library/README.md), [UI Automation table patterns](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-implementingtable).
