---
document:
  type: "backlog-item"
  id: "B-0022"
  title: "Share priority overflow across Fluent command surfaces"
  description: "Extract width-based item fitting so commands and trail entries stay reachable as layouts shrink."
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

# Share priority overflow across Fluent command surfaces

See [PLAN-0006](../plans/0006-fluent-follow-up/plan.md#slice-3--priority-overflow) for sequence and verification.

## Current behavior

`CommandBar` fits visible and overflow commands using control-specific width estimates. `BreadcrumbOverflow` separately chooses which ancestors to hide. [Command width](../../crates/hobel-fluent/src/command_bar.rs#L203) · [Breadcrumb overflow](../../crates/hobel-fluent/src/breadcrumb.rs#L84)

## Target behavior

- Add a Kit fitting policy over measured item widths, spacing and trigger width. Take stable IDs, required items and optional priority groups. Maintain display order and stable tie breaking, preserve groups when they fit, and reserve trigger space only when there are hidden actions.
- Use the policy for `CommandBar` and `Toolbar`, and for `BreadcrumbOverflow` while preserving their public behavior. Within a normal breadcrumb keep the first and current entries visible and move middle ancestors into an ordered menu. At widths where those entries still cannot fit, keep the current label and a reachable route to hidden ancestors.
- Let consumers choose an explicit fallback when mandatory items exceed the budget or the container is temporarily unmeasured. Favor a compact overflow trigger over clipped interactive targets. Keep labels, checked and disabled state, tooltips and action IDs when an item moves.
- Make the same layout policy available for optional title-bar command slots. Caption reservations, hit testing and the app title remain owned by the window host.

## Acceptance

- Test exact-fit and one-unit-under boundaries, menu reservation, grouped priorities, zero width, unexpected labels and mirrored display order. Resize repeatedly across a threshold without oscillating in a stationary window.
- If the focused action moves into overflow, focus the trigger and let users recover the action from the menu. Closing restores focus to a mounted target. Resizing with the menu open updates its contents or closes it predictably if the trigger goes away.
- Showcase a narrow editor toolbar and a deep route trail. Reach every hidden action by keyboard and pointer. Expose full names for truncated links and a useful label for overflow.

Fluent advises single-row toolbar overflow and labeled commands. Its breadcrumb narrows by collapsing ancestors and uses a shorter trail at extreme reflow widths. [Toolbar](https://fluent2.microsoft.design/components/web/react/core/toolbar/usage) · [Breadcrumb](https://fluent2.microsoft.design/components/web/react/core/breadcrumb/usage)
