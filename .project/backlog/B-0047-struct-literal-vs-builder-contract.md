---
document:
  type: "backlog-item"
  id: "B-0047"
  title: "Align struct-literal and builder contract across rules, types, and the hobel skill"
  description: "Resolve the contradiction between the hobel skill and repository rules on literal construction for 12 public types."
  status: "open"
  revision: 1
  created_at: "2026-12-23T10:44:33+01:00"
  updated_at: "2026-12-23T10:44:33+01:00"
  created_by: "agent"
  updated_by: "agent"
  changelog:
    - revision: 1
      reason: "Record contradiction between literal-construction rules, type APIs, and the hobel skill"
      changes: ["Document exact guidance, API surface, and example usage for all 12 listed types."]
  kind: "drift"
  priority: "P2"
  scope: ["AGENTS.md", "crates/hobel/**", "crates/hobel-core/**", "crates/hobel-kit/**", "crates/hobel-media/**", "crates/hobel-text/**", ".agents/skills/hobel/**"]
---

# Align struct-literal and builder contract across rules, types, and the `hobel` skill

## Current behavior

The bundled skill and the repository's contributor rules state opposite contracts for the same 12 public types:

- `.agents/skills/hobel/SKILL.md:132`: "Do not assume struct-literal stability on builder-extended types. Prefer constructors and builder methods on `AppSpec`, `Env`, `Elevation`, `PaletteSeed`, `OverlaySpec`, `TextStyle`, `RunOptions`, `ScrollSpec`, `Span`, `ByteFrame`, `SurfaceDraw`, and `LayerSpec`."
- `AGENTS.md:51`: "Apps build these types as literals, so adding a pub field breaks them: `AppSpec`, `Env`, `Elevation`, `PaletteSeed`, `OverlaySpec`, `TextStyle`, `RunOptions`, `ScrollSpec`, `Span`, `ByteFrame`, `SurfaceDraw`, `LayerSpec`. Add a builder method instead."
- `crates/hobel-core/AGENTS.md:15`: "Don't add public fields to struct-literal types re-exported by `hobel` (`Env`, `PaletteSeed`, etc.); add builder methods."

The types themselves do not uniformly offer the constructors and builders the skill recommends, and several doc comments direct callers to struct literals:

- `AppSpec` (`crates/hobel/src/tooling.rs:17-71`): has `AppSpec::new` and no builder methods; doc lines 54-55 say "Literals that set a few more fields end with `..AppSpec::new(..)`, so new fields don't break them." Example files: 32 literal, 98 constructor.
- `Env` (`crates/hobel/src/runtime/cx.rs:7-20`): has `Env::new` and `Default`, no builder methods. Example files: 9 literal, 62 constructor.
- `Elevation` (`crates/hobel-kit/src/tokens/kit.rs:114-148`): has `Default` and only `with_input`; doc lines 111-112 say "Build one from `Elevation::default`, setting its fields, and `Elevation::with_input` for the fields'." Example files: 0 literal, 0 constructor.
- `PaletteSeed` (`crates/hobel-kit/src/tokens/palette.rs:10-27`): has only `from_dynamic_palette`, no `new`, no `Default`, no builders. Example files: 1 literal, 0 constructor.
- `OverlaySpec` (`crates/hobel/src/overlay.rs:154-170`, `crates/hobel/src/overlay/options.rs:763-781`): has `OverlaySpec::new` and `options(OverlayOptions)`, no field builders. Example files: 6 literal, 8 constructor.
- `TextStyle` (`crates/hobel-core/src/tok.rs:63-134`): has `TextStyle::new` and builder methods (`italic`, `mono`, `family`, `lh`, `tracking`, `variations`, `features`, `optical_size`, `optical_sizing`). Example files: 8 literal, 63 constructor.
- `RunOptions` (`crates/hobel/src/window/spec/display.rs:177-180`): has `Default`, no `new`, no builders. Example files: 10 literal, 0 `new`/`default`.
- `ScrollSpec` (`crates/hobel/src/el/scroll.rs:422-443`): has `Default` and `stick_bottom()`, no builders. Example files: 36 literal, 6 `default`/`stick_bottom`.
- `Span` (`crates/hobel-text/src/layout/span.rs:23-107`): has `Default`, `Span::new`, and builders; doc line 19 states "`Span` stays literal-constructible". Example files: 0 literal, 2 constructor.
- `ByteFrame` (`crates/hobel-media/src/native_surface/mod.rs:81-87`): no `new`, no `Default`, no builders. Example files: 1 literal, 0 constructor.
- `SurfaceDraw` (`crates/hobel-media/src/native_surface/mod.rs:523-563`): no `new`, no `Default`, only `with_image_filter`. Example files: 1 literal, 0 constructor.
- `LayerSpec` (`crates/hobel/src/render.rs:221-234`): has `Default`, no `new`, no builders. Example files: 0 literal, 0 constructor.

## Why it matters

An app author following `.agents/skills/hobel/SKILL.md:132` looks for constructors and builder methods that do not exist on most of the listed types (`ByteFrame`, `PaletteSeed`, `RunOptions`, `LayerSpec`, `AppSpec`, `Env`, `OverlaySpec`, `ScrollSpec`, `Elevation`, `SurfaceDraw`). Meanwhile, contributors rely on `AGENTS.md:51` to keep those types literal-constructible and avoid breaking callers when adding fields.

## Done when

- One contract is chosen for these 12 types (for example, keeping them literal-constructible and distinguishing which ones also have constructors/builders, or adding missing constructors/builders before recommending them).
- `AGENTS.md`, `crates/hobel-core/AGENTS.md`, the affected type doc comments, and `.agents/skills/hobel/SKILL.md` state the same contract and accurately list which types have constructors or builder methods.
- `python3 scripts/check_skills.py .` passes.
