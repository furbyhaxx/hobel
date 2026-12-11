---
document:
  type: "backlog-item"
  id: "B-0025"
  title: "Apply a shared Fluent motion policy"
  description: "Use semantic transitions that honor the platform's reduced-motion preference."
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
  priority: "P3"
  scope: ["crates/hobel-fluent/**","crates/hobel/**","scripts/motion-audit/**"]
---

# Complete Fluent motion verification and resolve loading hitches

[PLAN-0006](../plans/0006-fluent-follow-up/plan.md#4-motion-b-0025) owns the execution sequence.

## Current implementation and evidence

`crates/hobel-fluent/src/motion.rs` resolves overlay, drawer, disclosure, selection and page motion from the effective theme; reduced motion and forced colors use immediate presence. Gallery and motion tests cover changes during animation. Normal and reduced popover audits passed after opt-in isolation pipeline warmup; the drawer passed in a subsequent run. Loading traces vary: alternating paired runs had one over-budget first-input frame in one run of each binary, with other runs passing. The measured time is frame elapsed time and can include waiting. See the [verification log](../plans/0006-fluent-follow-up/evidence/verification.md).

The loading outlier is intermittent, its rendering cause is unknown, and a visible native sequence still needs independent verification.

## Resolution

1. Reproduce on an idle host using the committed loading scenario and `--profile perf`; collect paired alternating runs and frame logs for the first and subsequent actions. Identify whether the timing is an app/runtime regression, first-use GPU work or host contention before changing the renderer or adding prewarming.
2. If a reproducible actionable cause exists, fix it in its owning layer and compare equivalent runs without omitting outliers. If measurements cannot establish a regression, preserve the numbers and uncertainty; do not assert a performance improvement.
3. Run normal/reduced popover, drawer and loading scenarios with the motion audit and inspect a visible native sequence. Exercise rapid reversal, a live motion preference change, completion/error status and idle settling.

## Acceptance

- Normal and reduced scenarios pass the applicable motion audit, or any remaining intermittent timing finding has an identified cause and a separately tracked, actionable resolution; no transition, interaction or indefinite-repaint failures remain.
- Focus and status changes do not wait for decoration, reduced motion takes effect during an active transition, and native visual observations are recorded separately from headless timing.

References: [Fluent motion](https://fluent2.microsoft.design/motion), [wait UX](https://fluent2.microsoft.design/wait-ux).
