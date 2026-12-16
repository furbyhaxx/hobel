---
document:
  type: "backlog-item"
  id: "B-0026"
  title: "Verify Fluent accessibility across controls and layouts"
  description: "Capture reproducible keyboard, assistive technology and reflow coverage and fix gaps in their owning layer."
  status: "open"
  revision: 4
  created_at: "2026-12-11T08:09:02+01:00"
  updated_at: "2026-12-16T14:31:00+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 4
      reason: "Record desktop appearance and speech results"
      changes: ["Verified theme changes and grid speech and corrected text sizing in search and Archive."]
  kind: "chore"
  priority: "P2"
  scope: ["crates/hobel-fluent/**","crates/hobel-kit/**","crates/hobel/**"]
---

# Finish Fluent accessibility and layout verification

[PLAN-0015](../plans/0015-fluent-follow-up/plan.md#5-accessibility-matrix-b-0026) owns the execution sequence. Component-specific failures belong to their owning backlog item or a new scoped item.

## Current implementation and evidence

The [verification log](../plans/0015-fluent-follow-up/evidence/verification.md) records runtime keyboard and accessibility-tree checks, RTL and long-label fixtures, simulated 200% text, UIA grid selection, and browser interaction at a 320 CSS px viewport. Kit accessibility and Fluent/gallery suites passed. Prior Windows baseline captures cover several system settings, but do not prove all current surfaces. Viewport emulation is not actual 400% browser zoom, UIA properties are not Narrator speech, and simulated text scale is not Windows text scaling.

Windows Speech Recap confirmed grid selection, clearing and sort order. The system accent, light/dark and Night sky checks passed with the scoped overlay mounted. Applying 200% text exposed a clipped column header and unscaled search text. See the verification log for fixes and retest scope.

## Resolution

1. Run keyboard and spoken checks for grid, split/menu buttons, command overflow, breadcrumbs, search, tags and progress/error announcements on a usable foreground Windows desktop. Record expected versus actual names, roles, states, focus order and Speech Recap; check dismissal and focus restoration.
2. Separately exercise actual Windows 200% text scaling, real 100%/150% mixed-DPI window movement, light/dark and contrast, accent changes and reduced motion. Preserve and restore original settings. Compare current captures with the established reference and check clipped labels, focus indicators and hit targets.
3. In a desktop browser that supports actual zoom, set 400%, confirm the effective viewport and exercise search, command overflow and grid navigation. Distinguish a wide table's local scrolling from page-wide overflow. Keep the 320 CSS px test as separate supporting evidence.
4. Fix any regressions in the responsible framework or Fluent layer, add focused tests and rerun the relevant matrix row. Record host, settings, reproduction, expected and observed result, and capture or precise reason a check remains unavailable.

## Acceptance

- Keyboard and screen-reader interaction, visual focus, roles and announcements are verified for the named scenarios; no focus trap, incorrect announcement or inaccessible control remains.
- Actual 200% system text, current-build 100%/150% mixed DPI and 400% browser zoom meet the reflow and legibility checks; system settings are restored.
- Each matrix row is passed with reproducible evidence or remains explicitly open with its host constraint and a named follow-up; an unavailable host is not reported as a passed spoken or physical check.

References: [Fluent accessibility](https://fluent2.microsoft.design/accessibility), [handoffs](https://fluent2.microsoft.design/handoffs).
