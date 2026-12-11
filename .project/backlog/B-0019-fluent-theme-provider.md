---
document:
  type: "backlog-item"
  id: "B-0019"
  title: "Add scoped Fluent themes and semantic tokens"
  description: "Resolve inherited Fluent tokens for controls and overlays within a window."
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
  scope: ["crates/hobel-fluent/**","crates/hobel-kit/**","crates/hobel/**"]
---

# Complete and verify scoped Fluent themes

[PLAN-0006](../plans/0006-fluent-follow-up/plan.md#1-scoped-themes-b-0019) owns the execution sequence.

## Current implementation and evidence

`crates/hobel-fluent/src/theme_scope.rs` supplies `FluentScope` and explicitly passes the resolved scope to controls and overlays. `theme.rs` supplies window appearance, accent, forced-color roles, density and elevation. The gallery's Export appearance popover exercises a nested scope. Mounted tests cover inherited and overridden values, separate windows, a simulated system accent and forced colors while the popover remains open. See the [verification log](../plans/0006-fluent-follow-up/evidence/verification.md).

The API currently relies on callers passing a scope; it is not evidence of automatic inherited-context propagation. A live Windows accent and contrast change has not been verified on the current build.

## Resolution

1. Compare the implemented explicit-scope contract with the existing acceptance requirements and document the intended app-facing ownership and overlay propagation. Check nested and sibling scopes, memo invalidation, and removal of a local override against the actual APIs. Add framework context propagation only if an acceptance case cannot be met by the supported contract; do not claim it already exists.
2. On a usable foreground Windows session, record the exact starting accent/mode and contrast theme, open the scoped appearance popover, change each setting, inspect trigger, overlay, sibling and native caption colors, then restore the settings even if the test fails. Fix any discovered propagation or contrast defects in the owning layer.
3. Verify the default light/dark/forced-color appearances and document a runnable nested-scope example. Keep forced system colors authoritative and preserve existing constructors.

## Acceptance

- Tests cover nesting, siblings, memo updates, overlay open/reopen and teardown, override removal and separate windows; a live system accent and contrast change passes while the popover is mounted.
- Default light/dark/contrast captures remain legible and callers can find the explicit scope and overlay contract in the public example.

References: [Fluent provider](https://fluent2.microsoft.design/components/web/react/core/fluentprovider/usage), [design tokens](https://fluent2.microsoft.design/design-tokens).
