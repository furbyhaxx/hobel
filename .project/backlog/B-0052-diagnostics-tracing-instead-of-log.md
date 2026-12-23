---
document:
  type: "backlog-item"
  id: "B-0052"
  title: "Replace log dev-dependency with tracing or isolate wgpu-hal log capture"
  description: "Only crates/hobel [dev-dependencies] depends on log = 0.4, solely to capture wgpu_hal log::debug! output in two DXBC shader files."
  status: "open"
  revision: 1
  created_at: "2026-12-23T10:44:33+01:00"
  updated_at: "2026-12-23T10:44:33+01:00"
  created_by: "agent"
  updated_by: "agent"
  changelog:
    - revision: 1
      reason: "Track moving diagnostics off log while preserving DXBC shader capture"
      changes: ["Inventory log dependency, call sites, and public API surface."]
  kind: "chore"
  priority: "P2"
  scope: ["crates/hobel/Cargo.toml", "crates/hobel/examples/regen_dxbc.rs", "crates/hobel/src/render/dxbc_tests.rs"]
---

# Replace `log` dev-dependency with `tracing` or isolate `wgpu-hal` log capture

## Current behavior

This workspace targets `tracing` rather than `log` for diagnostics. Today:

- `tracing` is not declared in any workspace `Cargo.toml` and no `tracing::` macros are used anywhere in the repository.
- `log = "0.4"` appears in a single manifest: `crates/hobel/Cargo.toml:300`, under `[dev-dependencies]`. It is not a library dependency of any crate, and no public API exposes `log` types.
- No crate emits `log::trace!`, `log::debug!`, `log::info!`, `log::warn!`, or `log::error!` events.
- Only two files use `log`, both to capture `wgpu_hal`'s debug shader output (`vendor/wgpu-hal/src/dx12/device.rs:462` calls `log::debug!("Naga generated shader for ...")`):
  - `crates/hobel/examples/regen_dxbc.rs:21-22,177-179` (`log::set_logger`, `log::set_max_level`, `impl log::Log for Capture`)
  - `crates/hobel/src/render/dxbc_tests.rs:14-16,28-29` (`impl log::Log for Capture`, `log::set_logger`, `log::set_max_level`)

## Why it matters

Keeping `log` in `crates/hobel/Cargo.toml` leaves a legacy logging dependency in the workspace. When introducing `tracing` for library diagnostics, library crates should emit events without installing a global subscriber; only binaries, examples, or test harnesses install one. Because `vendor/wgpu-hal` still emits through `log::debug!`, removing `log` from `dev-dependencies` requires deciding how `regen_dxbc.rs` and `dxbc_tests.rs` capture that output.

## Done when

- Library diagnostics introduced in the workspace use `tracing` (emitting events only, installing no subscriber in library code).
- `crates/hobel/examples/regen_dxbc.rs` and `crates/hobel/src/render/dxbc_tests.rs` either no longer rely on the `log` crate directly or explicitly document why the `dev-dependency` remains solely to receive `wgpu_hal`'s `log::debug!` shader dump.
- No public API exposes `log` types.
