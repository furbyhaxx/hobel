---
document:
  type: "backlog-item"
  id: "B-0015"
  title: "Accordion, cards and dividers"
  description: "Extract the settings expander as a reusable Fluent accordion."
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

Kit has Accordion, AccordionItem, Card and Divider. Fluent Panel and SettingsRow compose the gallery cards and a headless disclosure expands settings. A simple Divider is available through controls. See `crates/hobel-kit/src/containers/accordion.rs:46`.

## Work

Extract the settings expander as a reusable Fluent accordion. Expose single-open and multi-open models, plus Card header, preview, body and footer. Allow fully clickable cards and cards with independent actions. Style horizontal and vertical separators.

## Design guidance

An accordion progressively reveals related sections. A card groups a subject and its actions. Dividers communicate structure between groups. [Accordion](https://fluent2.microsoft.design/components/web/react/core/accordion/usage) · [Card](https://fluent2.microsoft.design/components/web/react/core/card/usage) · [Divider](https://fluent2.microsoft.design/components/web/react/core/divider/usage)

## Acceptance

Use Enter and Space on headers and inspect expanded state and panel relationships. Confirm a nested action fires exactly once, tab order follows content, and a noninteractive card has no hand cursor. Verify grouped rows and separators in light and contrast themes.
