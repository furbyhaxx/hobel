---
document:
  type: "backlog-item"
  id: "B-0007"
  title: "Fields, PasswordBox, NumberBox and text editing"
  description: "Compose Field, Label and InfoLabel around the existing editors."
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
  priority: "P1"
  scope: ["crates/hobel-kit/**", "crates/hobel-fluent/**"]
---

## Current behavior

TextBox styles the Hobel editor. Kit supplies Field, TextField, TextArea and NumberField. Hobel Edit owns masked input. The editor page already uses a multiline model. The Pickers and fields exhibit exercises the stepper and numeric editor. See `crates/hobel-fluent/src/text_box.rs:1`.

## Work

Compose Field, Label and InfoLabel around the existing editors. Use secure storage and accessibility handling from Hobel Edit for PasswordBox. Expose NumberBox and SpinButton through one numeric model. Apply Fluent focus and validation visuals to single-line TextBox and multiline TextArea.

## Design guidance

Give fields a persistent label. Keep explanatory and validation text next to its field. A spin control supports typed values as well as incremental adjustments. [Field](https://fluent2.microsoft.design/components/web/react/core/field/usage) · [Label](https://fluent2.microsoft.design/components/web/react/core/label/usage) · [InfoLabel](https://fluent2.microsoft.design/components/web/react/core/infolabel/usage) · [Input](https://fluent2.microsoft.design/components/web/react/core/input/usage) · [TextArea](https://fluent2.microsoft.design/components/web/react/core/textarea/usage) · [SpinButton](https://fluent2.microsoft.design/components/web/react/core/spin/usage)

## Acceptance

Associate the label, description and error with the editor. Verify masked values stay out of accessible value text, reveal returns focus, and paste and IME work. Test empty, invalid, min/max and step for numbers, plus newline, wrapping and scrolling for multiline text.
