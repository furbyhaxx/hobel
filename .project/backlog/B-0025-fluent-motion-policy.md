---
document:
  type: "backlog-item"
  id: "B-0025"
  title: "Apply a shared Fluent motion policy"
  description: "Use semantic transitions that honor the platform's reduced-motion preference."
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
  scope: ["crates/hobel-fluent/**","crates/hobel/**","scripts/motion-audit/**"]
---

# Apply a shared Fluent motion policy

See [PLAN-0006](../plans/0006-fluent-follow-up/plan.md#slice-7--motion) for sequence and verification.

## Current behavior

Hobel supplies animation and a reduced-motion preference. Fluent controls and the gallery choose motion independently. Skeletons already suppress pulsing under reduced motion, and drawers specify their own transitions. [Skeleton](../../crates/hobel-fluent/src/loading.rs#L48) · [Drawer](../../crates/hobel-fluent/src/drawer.rs#L95)

## Target behavior

- Define semantic presets for overlay entry/exit, disclosure, selection feedback and page changes. Resolve them through the effective Fluent theme and host motion preference. Use Hobel's existing animation tools and keep scheduling in the runtime.
- Start with popovers, menus and dialogs, then migrate one disclosure or navigation example. Explicitly test interruption, reversal, and switching the platform motion preference while an animation is active. Keep existing reduced-motion loading behavior.
- In reduced motion, skip decorative translation and scaling, use immediate transitions or brief opacity fades where appropriate, and allow no indefinite repaint for a static wait indicator. Preserve status text, focus and command effects throughout.

## Acceptance

- Compare before/after traces and captures for enter, exit and rapid reopen. Closing restores focus and names the correct target without waiting for decoration. Idle windows stop drawing when work finishes.
- Verify regular and reduced motion at runtime. Both reveal async progress and success/failure states. Test existing loading samples for regressions.
- Add or extend scenarios in `scripts/motion-audit` for representative transitions. Record commands, intervals measured and differences between trace evidence and live presentation.

Fluent motion guidance connects the transition to the action. Wait UX uses progress and status to communicate useful information while work is pending. [Motion](https://fluent2.microsoft.design/motion) · [Wait UX](https://fluent2.microsoft.design/wait-ux)
