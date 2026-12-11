---
document:
  type: "backlog-item"
  id: "B-0019"
  title: "Add scoped Fluent themes and semantic tokens"
  description: "Resolve inherited Fluent tokens for controls and overlays within a window."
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
  scope: ["crates/hobel-fluent/**","crates/hobel-kit/**","crates/hobel/**"]
---

# Add scoped Fluent themes and semantic tokens

See [PLAN-0006](../plans/0006-fluent-follow-up/plan.md#slice-5--scoped-theme) for sequence and verification.

## Current behavior

`FluentTheme::for_window` and `from_context` obtain window appearance and contrast. `FluentTheme::kit` bridges that resolved palette to Kit. Builders receive a theme explicitly. Per-control spacing, typography and surface values are spread through the crate, and overlays receive an explicit theme from the caller. [Window theme](../../crates/hobel-fluent/src/theme.rs#L43) · [Kit conversion](../../crates/hobel-fluent/src/controls.rs#L16) · [Popover](../../crates/hobel-fluent/src/popover.rs#L57)

## Target behavior

- Resolve window defaults, parent scope and local overrides in that order. Protect system contrast roles at each level. Keep native caption colors bound to the window theme.
- Expose typed semantic values for foreground and fill pairs, interaction states, focus, spacing, typography and elevation. Preserve the current values for default callers and keep existing explicit-theme constructors available.
- Make controls and their anchored or modal overlays read the same resolved scope. Reuse inherited context and invalidation in Hobel or Kit if they support this. Add the smallest generic primitive needed if a theme-dependent subtree or overlay cannot otherwise update correctly.
- Prove the API with two control families, including an overlay, and a gallery sample with sibling scopes. Keep motion defaults and the broader motion migration in B-0025.

## Acceptance

- Test inherited, overridden and sibling values, reopening and re-theming an open overlay, and teardown. A memoized control updates when its effective token changes. Siblings and other windows keep their own effective values.
- Flip light/dark, accent and system contrast with local overrides active. Text, focus and selection remain legible. Screenshot the uncustomized gallery to check the existing appearance.
- The public example shows an explicit theme and a nested scope. Applications can migrate one subtree at a time.

Fluent Provider establishes a theme boundary. Its design token guidance distinguishes reusable values from tokens named for their role. [Fluent Provider](https://fluent2.microsoft.design/components/web/react/core/fluentprovider/usage) · [Design tokens](https://fluent2.microsoft.design/design-tokens)
