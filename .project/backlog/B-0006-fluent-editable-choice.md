---
document:
  type: "backlog-item"
  id: "B-0006"
  title: "Editable ComboBox, AutoSuggestBox and TagPicker"
  description: "Extract the suggestion controller from gallery/search.rs into Kit."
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

Kit ranks subsequence matches by word boundaries and adjacent characters. The gallery exposes Select and the searchable option picker. The title-bar SearchBox owns its suggestion navigation in the example. See `crates/hobel-kit/src/overlays/combobox.rs:32`.

## Work

Extract the suggestion controller from gallery/search.rs into Kit. Keep committed value, typed text and highlighted option separate. Supply Fluent editable, free-text and multi-tag entry surfaces. Applications supply stable IDs and labels.

## Design guidance

Use a dropdown for choosing from a finite set, a combobox when typing helps, and individually removable tokens for multiple choices. [Combobox](https://fluent2.microsoft.design/components/web/react/core/combobox/usage) · [Dropdown](https://fluent2.microsoft.design/components/web/react/core/dropdown/usage) · [Select](https://fluent2.microsoft.design/components/web/react/core/select/usage) · [SearchBox](https://fluent2.microsoft.design/components/web/react/core/searchbox/usage) · [Tag](https://fluent2.microsoft.design/components/web/react/core/tag/usage) · [TagPicker](https://fluent2.microsoft.design/components/web/react/core/tagpicker/usage)

## Acceptance

Type a query, move through results and commit by Enter or pointer. Escape restores the previous selection. IME confirmation must finish composition first. Cover no matches, disabled choices, duplicate labels, removal of the last tag with Backspace, and a named listbox with an active option.
