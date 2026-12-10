---
document:
  type: "backlog-item"
  id: "B-0010"
  title: "Flyouts, TeachingTip, Tooltip, Popover and Drawer"
  description: "Provide Fluent Flyout and Popover with placement and dismissal over Kit."
  status: "open"
  revision: 2
  created_at: "2026-12-10T11:00:00+01:00"
  updated_at: "2026-12-10T15:42:00+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 2
      reason: "Complete the tooltip slice"
      changes: ["Recorded shared hover and focus timing and updated the remaining overlay tasks"]
  kind: "feature"
  priority: "P1"
  scope: ["crates/hobel-kit/**", "crates/hobel-fluent/**"]
---

## Current behavior

The gallery uses the Fluent tooltip on the scratchpad button. `FluentTheme::for_window` configures Hobel's tooltip look. Hobel owns delayed hover, keyboard focus, placement and dismissal. The gallery also mounts a Kit context menu and dialog. Kit provides anchored popovers and a mobile bottom sheet.

[Rendered tooltip in the gallery](../plans/0004-fluent-ui/evidence/overlay-tooltip.png).

## Work

Provide Fluent Flyout and Popover over Kit's anchored surfaces. Verify placement at the edges, scroll following, Escape order and focus return. Build TeachingTip with a target, optional action and dismiss control. Add inline and modal side drawers with distinct focus behavior. Exercise these surfaces in Field Notes.

## Design guidance

Use a brief tooltip for supplemental help, a popover for richer anchored content, and an optional teaching tip to introduce a feature in context. [Popover](https://fluent2.microsoft.design/components/web/react/core/popover/usage) · [Tooltip](https://fluent2.microsoft.design/components/web/react/core/tooltip/usage) · [Drawer](https://fluent2.microsoft.design/components/web/react/core/drawer/usage) · [TeachingTip](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/dialogs-and-flyouts/teaching-tip) · [Onboarding](https://fluent2.microsoft.design/onboarding)

## Acceptance

Test near each window edge and after scrolling the anchor. Escape unwinds one overlay at a time and returns focus. Tooltip content is descriptive and contains no actions. Tab stays within a modal drawer and can leave an inline drawer. Dismissing a teaching tip keeps its target usable.
