---
document:
  type: "backlog-item"
  id: "B-0048"
  title: "Switch Kit::neutral(cx.system_dark()) examples to Kit::for_cx"
  description: "Eleven example files with a Cx in scope call Kit::neutral(cx.system_dark()) instead of Kit::for_cx(cx.system_dark(), cx)."
  status: "open"
  revision: 1
  created_at: "2026-12-23T10:44:33+01:00"
  updated_at: "2026-12-23T10:44:33+01:00"
  created_by: "agent"
  updated_by: "agent"
  changelog:
    - revision: 1
      reason: "Record examples that bypass Kit::for_cx touch-target scaling"
      changes: ["List the 6 hobel-kit example files and 5 top-level Android example files calling Kit::neutral(cx.system_dark())."]
  kind: "drift"
  priority: "P2"
  scope: ["crates/hobel-kit/examples/**", "examples/android-alarm-clock/**", "examples/android-gallery/**", ".agents/skills/hobel/**"]
---

# Switch `Kit::neutral(cx.system_dark())` examples to `Kit::for_cx`

## Current behavior

The bundled skill instructs apps to construct the neutral kit with `Kit::for_cx` so touch targets scale automatically on touch devices:

- `.agents/skills/hobel/SKILL.md:135`: "use `Kit::for_cx` so touch targets automatically scale to >=44 pt on touch devices"
- `.agents/skills/hobel/references/ui-ux-craft.md:10`: "`hobel-kit` + `Kit::for_cx(cx.system_dark(), cx)`"
- `.agents/skills/hobel/references/ui-ux-craft.md:50`: "build controls with `Kit::for_cx(dark, cx)` so touch devices automatically get >=44 pt targets"

`Kit::for_cx` (`crates/hobel-kit/src/tokens/kit.rs:413-423`) calls `Kit::neutral(dark).adapt_to_cx(cx)`, which applies `Metrics::touch` when `cx.touch_controls()` is true.

Eleven example files have `cx` in scope yet call `Kit::neutral(cx.system_dark())` instead:

- Under `crates/hobel-kit/examples/` (6 files):
  - `crates/hobel-kit/examples/diff.rs:223`
  - `crates/hobel-kit/examples/markdown_large_bench/main.rs:27`
  - `crates/hobel-kit/examples/markdown_math.rs:34`
  - `crates/hobel-kit/examples/shell.rs:270` (line 201 also calls `Kit::neutral(dark)` inside a helper that does not take `cx`)
  - `crates/hobel-kit/examples/table.rs:90`
  - `crates/hobel-kit/examples/tree.rs:78`
- Under `examples/` (5 files, all Android examples):
  - `examples/android-alarm-clock/src/view.rs:9`
  - `examples/android-gallery/src/home/mod.rs:470`
  - `examples/android-gallery/src/hub.rs:105`
  - `examples/android-gallery/src/keyboard_dialog.rs:21`
  - `examples/android-gallery/src/platform_apis.rs:172`

By comparison, only `examples/android-gallery/src/mobile_shell.rs` and `examples/perf-lighthouse/src/scenes.rs` call `Kit::for_cx(`. Note also that `crates/hobel-fluent/src/controls.rs:17` calls `Kit::neutral(dark)` without taking `cx`, while `crates/hobel-islands/src/skin.rs:14-16` calls `Kit::neutral(...)` and then applies `with_touch_metrics()` when `self.touch_controls()` is true.

## Why it matters

Developers and agents copy patterns from Hobel's examples, especially the Android examples. Copying `Kit::neutral(cx.system_dark())` silently skips touch-target scaling on Android, iOS, and touch-enabled hosts, leaving controls undersized and failing the 44 pt accessibility check.

## Done when

- The 11 example files listed above use `Kit::for_cx(cx.system_dark(), cx)` (or explicitly document why a desktop-only benchmark keeps `Kit::neutral`).
- `.agents/skills/hobel/SKILL.md` and `.agents/skills/hobel/references/ui-ux-craft.md` stay consistent with the examples (and clarify whether `Kit::neutral` is only for tests or non-touch contexts without a `Cx`).
- `python3 scripts/check_skills.py .` passes.
