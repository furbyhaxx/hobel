---
document:
  type: "backlog-item"
  id: "B-0053"
  title: "Add accesskit_unix and accesskit_android to fallback and crates.io patch lists"
  description: "hobel-cli FALLBACK_PATCHES and scripts/publish-crates-readme.md list only 8 patched crates, missing accesskit_unix and accesskit_android."
  status: "open"
  revision: 1
  created_at: "2026-12-23T10:44:33+01:00"
  updated_at: "2026-12-23T10:44:33+01:00"
  created_by: "agent"
  updated_by: "agent"
  changelog:
    - revision: 1
      reason: "Record stale 8-entry patch lists missing accesskit_unix and accesskit_android"
      changes: ["Cite Cargo.toml, hobel-cli/build.rs, and publish-crates-readme.md."]
  kind: "drift"
  priority: "P2"
  scope: ["crates/hobel-cli/build.rs", "scripts/publish-crates-readme.md"]
---

# Add `accesskit_unix` and `accesskit_android` to fallback and crates.io patch lists

## Current behavior

Root `Cargo.toml:127-220`, `README.md:91-100`, and `.agents/skills/hobel/references/setup-and-cli.md:49-59` all list **10** `[patch.crates-io]` entries: `wgpu-hal`, `naga`, `winit`, `sctk-adwaita`, `parley_engine`, `accesskit_windows`, `accesskit_atspi_common`, `accesskit_unix`, `accesskit_macos`, and `accesskit_android`.

Two other places still list only **8**, omitting `accesskit_unix` and `accesskit_android`:

- `crates/hobel-cli/build.rs:12-21` (`FALLBACK_PATCHES`, used when `hobel-cli` is built outside the workspace root manifest).
- `scripts/publish-crates-readme.md:22-29` (the template README for crates.io).

## Why it matters

When `hobel-cli` is built from a crate tarball without the workspace root `Cargo.toml`, `hobel check --pins-only` uses `FALLBACK_PATCHES` and fails to flag missing `accesskit_unix` and `accesskit_android` patches. Apps following the crates.io README snippet omit those two patches as well, losing AT-SPI `TableCell` support on Linux and `isClickable` reporting on Android.

## Done when

- `crates/hobel-cli/build.rs:12-21` and `scripts/publish-crates-readme.md:22-29` include all 10 entries matching root `Cargo.toml:127-220` `[patch.crates-io]`.
- `python3 scripts/check_skills.py .` passes.
