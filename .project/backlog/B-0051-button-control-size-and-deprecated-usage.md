---
document:
  type: "backlog-item"
  id: "B-0051"
  title: "Document control_size(ControlSize::..) and replace deprecated ButtonSize call in hobel-kit"
  description: "ui-ux-craft.md omits the control_size builder name for ControlSize, and image_zoom still calls deprecated Button::size(ButtonSize::Small)."
  status: "open"
  revision: 1
  created_at: "2026-12-23T10:44:33+01:00"
  updated_at: "2026-12-23T10:44:33+01:00"
  created_by: "agent"
  updated_by: "agent"
  changelog:
    - revision: 1
      reason: "Track missing control_size guidance in skills and remaining deprecated ButtonSize call in hobel-kit"
      changes: ["Cite deprecated items in actions.rs, internal call in image_zoom/mod.rs, and ui-ux-craft.md."]
  kind: "drift"
  priority: "P2"
  scope: ["crates/hobel-kit/src/controls/actions.rs", "crates/hobel-kit/src/image_zoom/mod.rs", ".agents/skills/hobel/**"]
---

# Document `control_size(ControlSize::..)` and replace deprecated `ButtonSize` call in `hobel-kit`

## Current behavior

`crates/hobel-kit/src/controls/actions.rs` deprecates the old button sizing API in favor of `.control_size(ControlSize::..)`:

- `ButtonSize` (`crates/hobel-kit/src/controls/actions.rs:11-14`): `#[deprecated(note = "use `control_size(ControlSize::..)`: for a Button, Small → Regular, Normal → Large, Large → Large or ExtraLarge; for an IconButton, Small → Small, Normal → Regular, Large → Large")]`.
- `Button::size` (`crates/hobel-kit/src/controls/actions.rs:293-295`): `#[deprecated(...)]`.
- `IconButton::size` (`crates/hobel-kit/src/controls/actions.rs:521-523`): `#[deprecated(...)]`.
- `crates/hobel-kit/src/lib.rs:89` continues to re-export `ButtonSize`.

No skill, `site/` file, or `README.md` currently teaches `ButtonSize`, `Button::size`, or `IconButton::size`. However:

- `.agents/skills/hobel/references/ui-ux-craft.md:24` mentions "5 `ControlSize`s" without naming the `.control_size(ControlSize::..)` builder method or noting the `ButtonSize` deprecation mapping for migrating existing code.
- `crates/hobel-kit/src/image_zoom/mod.rs:438-442` still calls `.size(crate::ButtonSize::Small)` under `#[allow(deprecated)]` (while `crates/hobel-kit/tests/integration/control_size.rs:16,38` explicitly covers legacy `ButtonSize` heights).

## Why it matters

App authors reading the skill know `ControlSize` exists but are not given the `.control_size(ControlSize::..)` method name or how to migrate off `ButtonSize`/`.size(..)`. Internal `hobel-kit` code also continues to call the deprecated API.

## Done when

- `.agents/skills/hobel/references/ui-ux-craft.md:24` names `.control_size(ControlSize::..)` for `Button` and `IconButton` (and notes the `ButtonSize` replacement mapping if referencing legacy code).
- `crates/hobel-kit/src/image_zoom/mod.rs:442` uses `.control_size(crate::ControlSize::Regular)` (matching the 24 pt height documented in `actions.rs:8`) or documents why legacy sizing is retained.
- `python3 scripts/check_skills.py .` passes.
