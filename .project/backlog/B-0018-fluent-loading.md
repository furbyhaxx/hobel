---
document:
  type: "backlog-item"
  id: "B-0018"
  title: "Skeleton and loading-state transitions"
  description: "Add Fluent Skeleton text, circle and rectangle placeholders with stable geometry."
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
  priority: "P2"
  scope: ["crates/hobel-kit/**", "crates/hobel-fluent/**"]
---

## Current behavior

Kit provides Loader, Spinner, Progress and ProgressCircle. Fluent ProgressRing exposes both determinate progress and an indeterminate spinner. A skeleton layout and a shared loading-to-content example are missing. See `crates/hobel-kit/src/feedback.rs:79`.

## Work

Add Fluent Skeleton text, circle and rectangle placeholders with stable geometry. Compose a gallery scenario that moves through unknown wait, measurable progress, completion and failure. Honor reduced motion in the placeholder and spinner.

## Design guidance

A spinner covers an unknown duration. Use a determinate indicator for known progress and a skeleton when the structure of incoming content is predictable. [Spinner](https://fluent2.microsoft.design/components/web/react/core/spinner/usage) · [Skeleton](https://fluent2.microsoft.design/components/web/react/core/skeleton/usage) · [Wait UX](https://fluent2.microsoft.design/wait-ux)

## Acceptance

Switch from spinner to determinate without moving focus. Announce the region busy once, expose completion, hold geometry while replacing placeholders and verify the idle window stops requesting frames when loading ends.
