---
document:
  type: "plan"
  id: "PLAN-0009"
  title: "Compiler-free literal/token hot reload, mobile dev transport, and cross-crate asset/FFI metadata"
  description: "Close the edit-to-visible gap below 100 ms for token/literal/asset changes, add device-selected Android/iOS dev tunnels to hobel CLI, and let crates declare bundled assets and native Kotlin/Swift bridges."
  status: "draft"
  revision: 1
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-10T14:52:18+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Initial plan derived from RES-ui-framework-landscape-2026 (Dioxus Native dx/manganis/rsx-hotreload)"
      changes: ["Created PLAN-0009 covering literal/token hot reload, mobile dev tunnel, and cross-crate asset/FFI metadata"]
---

# Compiler-free literal/token hot reload, mobile dev transport, and cross-crate asset/FFI metadata

## Outcome

Editing a color token, spacing value, copy string, or bundled asset updates a running desktop or mobile Hobel app in **≤ 100 ms** without invoking `rustc`, while structural Rust edits continue through Hobel's guarded `subsecond::HotFn` or clean restart. Library crates can declare their own assets, permissions, and Kotlin/Swift bridges once so apps pick them up automatically at build time.

## Progress

- **Done** — Desktop `hobel dev` (`crates/hobel-cli/src/dev/`), AST hot-patch guard (`crates/hobel-cli/src/guard.rs`), `subsecond::HotFn` runtime (`crates/hobel/src/hot.rs`), Android/Apple build & install commands (`crates/hobel-cli/src/{android,apple,devices}.rs`).
- **Now** — Slice 1: live token/asset reload and compiler-free literal-site patching table.
- **Next** — Slice 2: Android `adb reverse` / iOS USB dev transport with build-ID verification and clean fallback.
- **Later** — Slice 3: cross-crate asset, permission, and Kotlin/Swift bridge metadata discovery in `hobel-cli`.

## Current behavior and entry points

| Area | Current files |
|---|---|
| Dev watcher & hot patcher | `crates/hobel-cli/src/dev/{mod,hot,restart,state,fingerprint}.rs`, `crates/hobel-cli/src/watch.rs`, `crates/hobel-cli/src/guard.rs` |
| Runtime hot-reload hook | `crates/hobel/src/hot.rs`, `crates/hobel/src/runtime/frame.rs` |
| Mobile CLI & device discovery | `crates/hobel-cli/src/{android,apple,devices,build_cmd}.rs`, `crates/hobel-cli/src/config/mod.rs` |
| Theme tokens | `crates/hobel-core/src/theme.rs`, `crates/hobel-kit/src/tokens/` |

Today `hobel dev` takes ~1–8 s per edit because every literal or token tweak triggers a Rust recompile and `subsecond` relink. Mobile builds require manual rebuild/reinstall cycles, and apps manually duplicate library asset/permission entries in `Hobel.toml`.

## Slice 1 — Live token/asset reload and literal-site patching

**Goal:** deliver ≤ 50 ms theme/asset reload and ≤ 100 ms Rust literal-site updates without recompiling, while preserving Hobel's no-mandatory-macro tenet.

- [ ] **Token & asset hot reload (zero macros):**
  - Watch theme token files (TOML/JSON) and declared asset paths in `crates/hobel-cli/src/watch.rs`.
  - Send `DevMessage::ReloadTokens` / `DevMessage::ReloadAsset { id, bytes, hash }` over a local-only dev socket; apply at frame boundary on the UI thread (file reads happen in `hobel-cli`, never on the app's UI thread).
- [ ] **Opt-in literal-site table (dev builds only):**
  - Add a lightweight dev-only lookup table (`crates/hobel/src/hot_literals.rs`) keyed by `(file, line, col)` / stable site ID for scalar numbers, colors, and string literals (zero overhead in release builds where sites compile to plain constants).
  - Extend `crates/hobel-cli/src/guard.rs` with a `syn`-based literal diff against the last compiled AST: if only literal values at registered sites changed, push `DevMessage::PatchLiterals` immediately; if structure, types, or expressions changed, fall through to existing `subsecond::HotFn` or restart.
- [ ] Show inline reload status / compile error overlay in dev mode while preserving the last good UI state.

**Tests:**
- Unit tests in `crates/hobel-cli/src/guard_tests.rs` verifying literal-only diff detection, structural-change fallback, type-mismatch rejection, and multi-site edits.
- End-to-end test in `crates/hobel-cli/src/dev/tests.rs` measuring literal patch round-trip and verifying state preservation.

**Done when:** changing a spacing/color/string literal or asset file updates a running debug app without running `cargo`, and structural edits cleanly fall back to `HotFn`/restart.

## Slice 2 — Authenticated mobile dev transport (`adb reverse` + iOS USB)

**Goal:** bring the same live token/literal/asset/inspector loop to Android devices/emulators and iOS simulators/devices.

- [ ] Extend `crates/hobel-cli/src/android.rs` with `hobel dev --android [--device <serial>]`:
  - Select target device via `devices.rs`, set up `adb -s <serial> reverse tcp:<port> tcp:<port>`, inject per-session random dev token + build fingerprint via launch intent extras (debug builds only).
  - Clean up `adb reverse --remove` reliably on Ctrl-C, crash, or exit.
- [ ] Reject mismatched build fingerprints cleanly with an actionable message ("app build out of date — rebuilding APK").
- [ ] Support unrooted physical Android devices (never require `adb root`).
- [ ] Wire the same dev-channel framing for iOS simulator (`127.0.0.1`) and prepare the framing for USB `usbmuxd` tunneling on physical iPhones (where binary code patching is blocked by code signing, making literal/token/asset reload especially valuable).

**Tests:**
- Unit tests for device selection, build-ID mismatch handling, and tunnel teardown state machine (`hobel::machine`).

**Done when:** `hobel dev --android` connects to an emulator or physical device over `adb reverse`, streams logs/inspector data, and hot-reloads tokens/assets/literals without reinstalling the APK.

## Slice 3 — Cross-crate asset, permission, and Kotlin/Swift bridge metadata (sparse)

- Define an optional `[package.metadata.hobel]` schema in `Cargo.toml` (assets, Android permissions/Gradle deps/Kotlin sources, iOS Info.plist keys/Swift sources/frameworks) discovered via `cargo metadata` in `crates/hobel-cli/src/cargo_meta.rs`.
- Merge metadata deterministically with clear conflict diagnostics (duplicate asset IDs, incompatible min-SDK, conflicting permissions) instead of silent overwrites.
- Generate content-hashed asset manifests for desktop, web, Android, and iOS bundles.

## What not to do

- Never expose the dev hot-reload or patch socket on public network interfaces without explicit pairing and authentication.
- Never claim physical-iOS binary code patching via `subsecond` (blocked by iOS code signing); be explicit that physical iOS uses literal/token/asset reload or split-process dev mode.
- Never force an RSX/template macro onto Hobel view functions.
