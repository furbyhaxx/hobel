---
document:
  type: "backlog-item"
  id: "B-0014"
  title: "InfoBar, MessageBar, actionable Toast and InfoBadge"
  description: "Add InfoBar/MessageBar variants for information, success, warning and error."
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

Kit exposes Toast, ToastStack, ToastRegion and Badge. Fluent can render an accent badge. Inline severity bars, badge attachment and a gallery scenario for toast actions remain open. See `crates/hobel-kit/src/overlays/toast/stack.rs:43`.

## Work

Add InfoBar/MessageBar variants for information, success, warning and error. Support dismissible and persistent bars. Skin the existing toast queue and support an optional action such as Undo. Attach a compact dot, count or icon InfoBadge to a named destination.

## Design guidance

Inline messages belong beside the affected content. Toasts are transient feedback. A small badge summarizes a status or count on another item. [MessageBar](https://fluent2.microsoft.design/components/web/react/core/messagebar/usage) · [Toast](https://fluent2.microsoft.design/components/web/react/core/toast/usage) · [Badge](https://fluent2.microsoft.design/components/web/react/core/badge/usage) · [InfoBadge](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/info-badge) · [Windows InfoBar](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/infobar)

## Acceptance

Exercise each severity without relying on color. Test actionless notices, an Undo action that runs once, explicit dismissal, focus and hover during expiry, successive announcements, a count over 99, and a meaningful accessible badge label.
