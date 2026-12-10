---
document:
  type: "backlog-item"
  id: "B-0013"
  title: "List, draggable items, drag and drop, and checked TreeView"
  description: "Share stable item IDs and change events in Kit."
  status: "open"
  revision: 1
  created_at: "2026-12-10T11:00:00+01:00"
  updated_at: "2026-12-10T11:00:00+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 1
      reason: "Track the remaining Fluent component work and its shared Hobel dependencies"
      changes: ["Recorded existing implementation, design references and acceptance criteria"]
  kind: "feature"
  priority: "P1"
  scope: ["crates/hobel-kit/**", "crates/hobel-fluent/**"]
---

## Current behavior

Kit supplies List, SortableList, virtual rows and Tree. The gallery renders an expandable file tree with single selection. Its selection is independent of any checkbox state. See `crates/hobel-kit/src/sortable/list.rs:113`.

## Work

Share stable item IDs and change events in Kit. Add Fluent list rows, drop insertion indicators and keyboard reordering. Add a TreeView checkbox mode with checked, unchecked and mixed branches. Keep tree expansion, row selection and checking independent. Specify accepted payload types and operations on drop targets.

## Design guidance

Lists present peer items and trees express a hierarchy. Drag-and-drop needs a visible target and feedback about the intended operation. [List](https://fluent2.microsoft.design/components/web/react/core/list/usage) · [Tree](https://fluent2.microsoft.design/components/web/react/core/tree/usage) · [Windows drag and drop](https://learn.microsoft.com/en-us/windows/apps/develop/data/drag-and-drop)

## Acceptance

Reorder within and between two lists, auto-scroll near a boundary, cancel a drag and restore the prior order. Reach the same result by keyboard. Check a parent, uncheck one child, collapse and re-expand, and verify mixed state and focus persist. Reject unsupported payloads without changing the model.
