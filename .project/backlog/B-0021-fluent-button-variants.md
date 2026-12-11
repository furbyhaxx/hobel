---
document:
  type: "backlog-item"
  id: "B-0021"
  title: "Add Fluent MenuButton, SplitButton and CompoundButton"
  description: "Expose common Fluent action variants using shared button and menu behavior."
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

# Add Fluent MenuButton, SplitButton and CompoundButton

See [PLAN-0006](../plans/0006-fluent-follow-up/plan.md#slice-2--button-variants) for sequence and verification.

## Current behavior

`Button` supplies appearance, icon, disabled state and one action. Separate menu code uses Kit's command model. Apps currently compose menu triggers, split actions and support text themselves. [Button](../../crates/hobel-fluent/src/button.rs#L20) · [Menu bar](../../crates/hobel-fluent/src/menu_bar.rs#L1)

## Target behavior

- Give `MenuButton` one named trigger with popup and expanded state. Give `SplitButton` a primary action and an independently named menu trigger with separate focus and disabled states.
- Give `CompoundButton` a primary label and optional supporting text which wraps and is exposed as a description. Share the existing Fluent appearance, typography, pointer and disabled behavior.
- Use Kit headless buttons and commands, anchored menu placement and the existing menu's navigation/dismissal. Keep one command definition usable from the menu and other action surfaces. A right-to-left layout mirrors placement while preserving logical focus order.

## Acceptance

- Exercise opening by keyboard and pointer, command dispatch exactly once, Escape and outside dismissal, trigger focus restoration, and independently disabled split segments. Verify menu commands report disabled and checkable state.
- Verify two separate accessible split targets, the menu trigger's expanded state and the compound label/description. Check long text, dark/light, contrast and 200% text size.
- Add functional gallery examples for all three variants using shared command callbacks, including one split action with a visible primary result.

Microsoft's button guidance defines dropdown menus, a split default action, and support text for compound actions. [Fluent Button](https://fluent2.microsoft.design/components/web/react/core/button/usage) · [Fluent Menu](https://fluent2.microsoft.design/components/web/react/core/menu/usage)
