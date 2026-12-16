---
document:
  type: "backlog-item"
  id: "B-0025"
  title: "Apply a shared Fluent motion policy"
  description: "Use semantic transitions that honor the platform's reduced-motion preference."
  status: "open"
  revision: 4
  created_at: "2026-12-11T08:09:02+01:00"
  updated_at: "2026-12-16T13:54:33+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 4
      reason: "Verify reduced drawer entrances and button feedback"
      changes: ["Recorded six passing headless scenarios and kept foreground verification open."]
  kind: "feature"
  priority: "P3"
  scope: ["crates/hobel-fluent/**","crates/hobel/**","scripts/motion-audit/**"]
---

# Complete Fluent motion verification and resolve loading hitches

[PLAN-0015](../plans/0015-fluent-follow-up/plan.md#4-motion-b-0025) owns the execution sequence.

## Current implementation and evidence

`crates/hobel-fluent/src/motion.rs` resolves overlay, drawer, disclosure, selection and page motion from the effective theme; reduced motion and forced colors use immediate presence. Gallery and motion tests cover changes during animation. All six [paired headless scenarios](../plans/0015-fluent-follow-up/evidence/verification.md#motion-measurements) passed after correcting drawer descendant entrances and button feedback. The prior loading outlier did not recur in seven pairs. Its cause remains unknown.

## Resolution

1. Inspect the normal and reduced popover, drawer and loading scenes on a visible Windows desktop. Exercise rapid reversal, a live preference change during entry, completion and error announcements and idle settling. Record these results separately from the headless timings.
2. If the loading outlier recurs, repeat `scripts/motion-audit/run.sh target/motion-audit fluent` with compilation idle and compare the per-stage frame logs. Keep all outliers and attribute the cost before changing renderer warmup.

## Acceptance

- Normal and reduced scenarios pass the applicable motion audit, or any remaining intermittent timing finding has an identified cause and a separately tracked, actionable resolution; no transition, interaction or indefinite-repaint failures remain.
- Focus and status changes do not wait for decoration, reduced motion takes effect during an active transition, and native visual observations are recorded separately from headless timing.

References: [Fluent motion](https://fluent2.microsoft.design/motion), [wait UX](https://fluent2.microsoft.design/wait-ux).
