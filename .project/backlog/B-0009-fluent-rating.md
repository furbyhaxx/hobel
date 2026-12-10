---
document:
  type: "backlog-item"
  id: "B-0009"
  title: "RatingControl and selection feedback"
  description: "Implement a bounded value and pointer-preview state in Kit, then apply Fluent star outlines, filled values and a read-only appearance."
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

Kit owns radio group selection and the range slider. Fluent supplies radio, checkbox, switch and slider skins. There is no reusable star rating in hobel-fluent. See `crates/hobel-kit/src/controls/radio.rs:19`.

## Work

Implement a bounded value and pointer-preview state in Kit, then apply Fluent star outlines, filled values and a read-only appearance. Keep hovering separate from committing. Support a named maximum and clearing when enabled.

## Design guidance

A rating can display an existing score or invite input. A radio group represents one choice and a switch represents an immediate on/off setting. [Rating](https://fluent2.microsoft.design/components/web/react/core/rating/usage) · [Windows rating](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/rating) · [RadioGroup](https://fluent2.microsoft.design/components/web/react/core/radiogroup/usage) · [Switch](https://fluent2.microsoft.design/components/web/react/core/switch/usage)

## Acceptance

Preview three stars without changing the model. Click or use arrows to set a value. Test RTL, read-only, disabled and empty states, and the announced value such as 3 of 5. Verify the existing switch and radio remain usable in system contrast.
