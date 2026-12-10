---
document:
  type: "backlog-item"
  id: "B-0010"
  title: "Flyouts, TeachingTip, Tooltip, Popover and Drawer"
  description: "Provide Fluent Flyout and Popover with placement and dismissal over Kit."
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

The gallery mounts Kit Tooltip, context Menu and Dialog on the root overlay layer. Kit also has Popover and mobile BottomSheet. Tooltip visibility is still wired per trigger. See `crates/hobel-fluent/examples/gallery/catalog.rs:260`.

## Work

Provide Fluent Flyout and Popover with placement and dismissal over Kit. Extract hover/focus timing into a reusable tooltip trigger. Build TeachingTip with a target, optional action and dismiss control. Add inline and modal side drawers with distinct focus behavior.

## Design guidance

Use a brief tooltip for supplemental help, a popover for richer anchored content, and an optional teaching tip to introduce a feature in context. [Popover](https://fluent2.microsoft.design/components/web/react/core/popover/usage) · [Tooltip](https://fluent2.microsoft.design/components/web/react/core/tooltip/usage) · [Drawer](https://fluent2.microsoft.design/components/web/react/core/drawer/usage) · [TeachingTip](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/dialogs-and-flyouts/teaching-tip) · [Onboarding](https://fluent2.microsoft.design/onboarding)

## Acceptance

Test near each window edge and after scrolling the anchor. Escape unwinds one overlay at a time and returns focus. Tooltip content is descriptive and contains no actions. Tab stays within a modal drawer and can leave an inline drawer. Dismissing a teaching tip keeps its target usable.
