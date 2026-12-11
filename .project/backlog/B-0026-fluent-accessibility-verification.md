---
document:
  type: "backlog-item"
  id: "B-0026"
  title: "Verify Fluent accessibility across controls and layouts"
  description: "Capture reproducible keyboard, assistive technology and reflow coverage and fix gaps in their owning layer."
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
  kind: "chore"
  priority: "P2"
  scope: ["crates/hobel-fluent/**","crates/hobel-kit/**","crates/hobel/**"]
---

# Verify Fluent accessibility across controls and layouts

See [PLAN-0006](../plans/0006-fluent-follow-up/plan.md#slice-8--accessibility-closure) for sequence and verification.

## Current behavior

Field Notes has a documented Windows replay and spot checks for Narrator, contrast theme, live accent and DPI transitions. Coverage still varies by control. The audit identified missing systematic evidence for text scaling, narrow reflow and component-by-component keyboard/announcement behavior. See [the running evidence](../plans/0004-fluent-ui/evidence/running/results.md#foreground-windows-verification).

## Target behavior

- Build a repeatable matrix from the existing replay with first-class keyboard, pointer and screen reader scenarios for grid, button menus, toolbar overflow, breadcrumb, title-bar search and tags. Include disabled, empty and loading states as relevant. Check accessibility roles, relationships and focus in automated tests and supplement them with spoken output from Narrator.
- Verify light, dark, Windows contrast themes, a live accent change, reduced motion, left-to-right and right-to-left and a long-string locale fixture. Exercise a 100% to 150% mixed-display transition, 200% text scaling independently of DPI, and a compact window with keyboard-only use. Check a representative web harness at 400% zoom with a 320 CSS px effective viewport when supported.
- Record the host, scale, theme, steps and result for every scenario. Fix issues with shared focus, roles or announcements in the owning Hobel/Kit layer. Keep Fluent styling and composed interaction changes in Fluent.

## Acceptance

- A keyboard-only user can enter and exit each composite, follow visible focus, invoke a command and dismiss overlays. Focus returns to a mounted control. Narrator reports the expected name, role and change once for selection, expanded state and status.
- At 200% text scale, labels, interaction and focus indicators remain usable. A narrow native window and a supported web harness reflow without page-wide two-axis scrolling. Wide tabular data can scroll locally.
- Preserve the previous native caption and mixed-DPI replay and compare light/dark/contrast captures. If a host or device is unavailable, mark those rows as unverified with the reason and a named follow-up in the plan. Give evidence only for the platforms and tasks exercised.

Microsoft's guidance covers keyboard access, text resizing and reflow. Its handoff guidance calls for specifying states and accessibility behavior. [Accessibility](https://fluent2.microsoft.design/accessibility) · [Handoffs](https://fluent2.microsoft.design/handoffs)
