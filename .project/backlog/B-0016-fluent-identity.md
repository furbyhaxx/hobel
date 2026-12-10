---
document:
  type: "backlog-item"
  id: "B-0016"
  title: "Avatar, Persona and AvatarGroup"
  description: "Share image loading, initials fallback and sizing in Kit."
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

Kit has Avatar, and Hobel can decode and cache profile images. Fluent has no desktop Persona or AvatarGroup API. See `crates/hobel-kit/src/mobile/widgets.rs:105`.

## Work

Share image loading, initials fallback and sizing in Kit. Compose a Persona with primary and secondary text and optional presence, then an AvatarGroup with an accessible overflow trigger and list.

## Design guidance

Avatar represents a person or group, Persona adds identifying details, and AvatarGroup collects people with a compact overflow affordance. [Avatar](https://fluent2.microsoft.design/components/web/react/core/avatar/usage) · [Persona](https://fluent2.microsoft.design/components/web/react/core/persona/usage) · [AvatarGroup](https://fluent2.microsoft.design/components/web/react/core/avatargroup/usage)

## Acceptance

Try missing, loading and failed images, a single-word name and non-Latin names. Read the full person name once. Open overflow with the keyboard, select a hidden person and verify focus returns to the trigger. Presence remains understandable without color.
