---
document:
  type: "backlog-item"
  id: "B-0024"
  title: "Add standalone Fluent Tag and TagGroup"
  description: "Share consistent tag interactions and visuals with the existing TagPicker."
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
  priority: "P3"
  scope: ["crates/hobel-fluent/**","crates/hobel-kit/**"]
---

# Add standalone Fluent Tag and TagGroup

See [PLAN-0006](../plans/0006-fluent-follow-up/plan.md#slice-6--tags) for sequence and verification.

## Current behavior

`EditableChoice::tag_picker` renders selected chips within the editor. Apps that display or remove tags independently of the picker currently build those controls themselves. [EditableChoice](../../crates/hobel-fluent/src/editable_choice.rs#L117)

## Target behavior

- Define standalone informational and dismissible tags, with an app-owned selection mode when tags serve as filters. The parent supplies stable IDs, accessibility labels and activation/removal callbacks. Informational tags receive no tab stops.
- Give `TagGroup` a label, logical keyboard order, spacing and wrapping. If a constrained layout groups items behind a count, expose their full labels and actions in the overflow surface.
- Share chip rendering and headless removal/focus behavior with `EditableChoice::tag_picker`. After removing a focused tag, move focus to the next available tag, the previous tag, then the group fallback or editor. Keep Delete/Backspace scoped to the focused tag. Backspace at an empty picker may reach the last tag and must leave ordinary text editing intact.

## Acceptance

- Show passive note labels, removable active filters and TagPicker side by side. Verify independent pointer dismissal, keyboard removal, focus recovery and full text names for shortened labels.
- Test reorder, first/last tag removal, empty group, disabled behavior, duplicate display labels with distinct IDs and removal announcements. Check wrap in right-to-left and at 200% text size.
- Run `crates/hobel-fluent/tests/editable_choice.rs` and add regression coverage for text editing with tags mounted.

Fluent Tag and TagPicker guidance distinguish descriptive tags from tags users can interact with, with the picker handling entry and selection. [Tag](https://fluent2.microsoft.design/components/web/react/core/tag/usage) · [TagPicker](https://fluent2.microsoft.design/components/web/react/core/tagpicker/usage)
