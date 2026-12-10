---
document:
  type: "backlog-item"
  id: "B-0017"
  title: "Carousel, Image, Icon, Text and Link"
  description: "Expose named type roles and link treatments, image fit and fallback, and meaningful-image versus decorative semantics."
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

Fluent includes Regular and Filled system icon fonts, and Hobel provides text, inline links and decoded images. The Overview already displays original cover art. Shared Fluent media treatments and a carousel are missing. See `crates/hobel-fluent/src/icons.rs:1`.

## Work

Expose named type roles and link treatments, image fit and fallback, and meaningful-image versus decorative semantics. Compose a manually navigable Carousel with position indicators, previous/next commands and optional pausable rotation.

## Design guidance

Use descriptive link text, attach names to meaningful imagery, and give people control over carousel movement. [Carousel](https://fluent2.microsoft.design/components/web/react/core/carousel/usage) · [Image](https://fluent2.microsoft.design/components/web/react/core/image/usage) · [Icon](https://fluent2.microsoft.design/components/web/react/core/icon/usage) · [Text](https://fluent2.microsoft.design/components/web/react/core/text/usage) · [Link](https://fluent2.microsoft.design/components/web/react/core/link/usage)

## Acceptance

Check alt text and fallback when an image fails. Verify a decorative icon is skipped and an icon-only command has a name. Navigate slides in RTL with a keyboard, announce position, pause rotation on interaction and respect reduced motion. Verify wrapped link focus and activation.
