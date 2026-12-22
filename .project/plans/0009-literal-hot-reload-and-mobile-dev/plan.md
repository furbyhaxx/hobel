---
document:
  type: "plan"
  id: "PLAN-0009"
  title: "Compiler-free literal/token hot reload, mobile dev transport, and cross-crate asset/FFI metadata"
  description: "Close the edit-to-visible gap below 100 ms for token/literal/asset changes, add device-selected Android/iOS dev tunnels to hobel CLI, and let crates declare bundled assets and native Kotlin/Swift bridges."
  status: "draft"
  revision: 12
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-22T13:08:46+01:00"
  created_by: "nukii"
  updated_by: "agent"
  changelog:
    - revision: 12
      reason: "Record debug frame timing and Android state retention"
      changes: ["Cover Android emulator transport, bundle fixtures and desktop recovery"]
---

# Compiler-free literal/token hot reload, mobile dev transport, and cross-crate asset/FFI metadata

## Outcome

Editing a color token, spacing value, copy string, or bundled asset updates a running desktop or mobile Hobel app in **≤ 100 ms** without invoking `rustc`, while structural Rust edits continue through Hobel's guarded `subsecond::HotFn` or clean restart. Library crates can declare their own assets, permissions, and Kotlin/Swift bridges once so apps pick them up automatically at build time.

## Progress

- **Done** — Desktop `hobel run` (`crates/hobel-cli/src/dev/`), AST hot-patch guard (`crates/hobel-cli/src/guard.rs`), `subsecond::HotFn` runtime (`crates/hobel/src/hot.rs`), Android/Apple build & install commands (`crates/hobel-cli/src/{android,apple,devices}.rs`).
- **Done** — Desktop hot mode watches known source directories in `crates/hobel-cli/src/dev/hot/changes.rs`. Ordinary edits reread only notified paths. A periodic scan covers missed events, polling covers unsupported hosts, and changes still go through `classify_change`.
- **Done** — Desktop debug restart mode handles `[run] tokens` in `crates/hobel-cli/src/dev/tokens.rs`. The CLI excludes the configured JSON file from source changes, authenticates one loopback peer with a per-launch secret and delivers bounded string maps. Tests in `dev/tokens_tests.rs` cover stale peers, initial delivery, atomic edits, malformed values and size limits.
- **Done** — `AppHandle::watch_dev_tokens` in `crates/hobel/src/app/dev_tokens.rs` queues the latest valid snapshot through `update_if`. The desktop debug journal accepted an accent edit after selecting Headland, expanding record 4 and scrolling. A real-time headless capture showed the new accent and preserved the scrolled, expanded row without a rebuild. See `examples/mobile-lab/README.md` for replay steps.
- **Done** — Flat TOML themes use the same bounded string snapshot as JSON. Guarded hot mode excludes registered token paths during native refresh and periodic reconciliation. Mobile debug registration shares the receiver when a host supplies credentials.
- **Done** — Declared reload assets carry their content hash and bytes beside tokens. The receiver verifies lengths and hashes before delivering one pending snapshot. App-owned `DevReload` exposes status and errors. Binary decoding remains an app responsibility.
- **Done** — Desktop `[run] literals` and `hobel::dev_literal!` use stable string IDs. Only a registered full snapshot receiver can enable AST-checked literal patching. Test syntax recovery and value reversion in mobile-lab. Real latency measurements remain pending.
- **Done** — With an active literal receiver, Rust-only compiler fallback uses Cargo check before replacing the app. A failed check preserves the last successful values. The CLI smoke fixture in `crates/hobel-cli/tests/desktop_reload.rs` records frames from a small protocol peer. It does not establish presented latency or cover linker failures.
- **Done** — Desktop structural fallback, syntax and compiler recovery passed in a real CLI child. Warm save-to-receipt medians across 20 samples per input were 17.9 ms for TOML, 17.5 ms for a small asset and 35.4 ms for a string literal. These exclude rendering. Android debug launch uses adb reverse and compares the installed APK digest. Simulator launch isolation passed with stubbed Apple commands.
- **Done** — The Android 16 emulator ran the journal through the CLI with a selected serial, adb reverse, authenticated inspector and no root. Edits to the accent, region asset and title updated the same process with Headland selected and record 4 expanded. Reverting restored the original UI. Exiting removed the reverse rule. Windows debug timing from start of file write to the first changed on_frame_drawn callback measured medians of 12.9 ms for tokens, 13.6 ms for assets and 44.2 ms for literals. Ten samples per input after two warmups each included maxima of 15.1, 17.9 and 99.1 ms. These measurements exclude display scanout.
- **Now** — All 57 CLI unit tests and the desktop recovery fixture passed. Cargo fixtures resolved assets for desktop, web, APK and iOS. Android packaging supports Gradle JAR dependencies and iOS plist metadata currently accepts strings.
- **Next** — Confirm unrooted physical Android, native Apple packaging and live simulator execution. Physical iPhone development still requires a paired USB bridge. Reconnect after a disconnect by restarting the CLI.

## Implementation order and verification

The CLI owns file observation, reading and patch classification. The dev runtime owns validation and frame-boundary application. Coordinate frame hooks and the mobile-lab fixture on the integration branch. The TSX preview server in `crates/hobel-cli/src/preview/server.rs` serves a separate player. Preserve its reload behavior and keep native patch traffic off that endpoint.

1. Keep `cargo test -p hobel-cli --lib -- watch guard dev::` green. The native source watcher batches events for 8 ms, checks the child within 120 ms while idle and reconciles the source set every second. These are scheduling intervals. Measure a changed frame separately from a protocol acknowledgment. Preserve atomic replacement, temporary disappearance, ignored build output, shutdown and structural fallback coverage when adding token and asset routing.
2. Extend the verified desktop JSON path to declared assets and the compiled hot runner. Use authenticated loopback, a build fingerprint and bounded messages. Reject malformed or stale updates without losing the last good frame. In mobile-lab, change a color with an open menu and a scrolled feed. Assert preserved state, no compiler invocation and no idle frames. Extend to literals, including edits that shift source locations and mixed structural edits.
3. Measure save completion to first presented changed frame with separate detection, delivery and application timings. Alternate baseline and candidate runs on the same app and device. Retain outliers and report median and p95 separately for assets and literals. A socket acknowledgment alone does not establish the 50/100 ms targets.
4. Reuse the verified protocol for Android first, then iOS. Test reconnect, wrong device, obsolete build, unauthorized peer and tunnel cleanup. Record simulator and hardware evidence separately. Keep cross-crate packaging independent of the fast edit path.

## Current behavior and entry points

| Area | Current files |
|---|---|
| Dev watcher & hot patcher | `crates/hobel-cli/src/dev/{mod,hot,restart,state,fingerprint}.rs`, `crates/hobel-cli/src/watch.rs`, `crates/hobel-cli/src/guard.rs` |
| Runtime hot-reload hook | `crates/hobel/src/hot.rs`, `crates/hobel/src/runtime/frame.rs` |
| Mobile CLI & device discovery | `crates/hobel-cli/src/{android,apple,devices,build_cmd}.rs`, `crates/hobel-cli/src/config/mod.rs` |
| Theme tokens | `crates/hobel-core/src/theme.rs`, `crates/hobel-kit/src/tokens/` |

Registered literals use a guarded syntax comparison. Structural desktop edits use the compiler. Structural mobile edits request a new launch and retain the last valid view. Optional package metadata is merged in `crates/hobel-cli/src/cargo_meta/bundle.rs`.

## Slice 1 — Live token/asset reload and literal-site patching

**Goal:** deliver ≤ 50 ms theme/asset reload and ≤ 100 ms Rust literal-site updates without recompiling, while preserving Hobel's no-mandatory-macro tenet.

- [x] **Token & asset hot reload (zero macros):**
  - [x] Watch JSON and TOML token files in desktop debug restart and hot modes.
  - [x] Watch declared asset paths. Keep payload and decoded image memory bounded.
  - Send `DevMessage::ReloadTokens` / `DevMessage::ReloadAsset { id, bytes, hash }` over a local-only dev socket; apply at frame boundary on the UI thread (file reads happen in `hobel-cli`, never on the app's UI thread).
- [x] **Opt-in literal-site table (dev builds only):**
  - Use the app-owned development snapshot (`crates/hobel/src/dev_reload.rs`) keyed by `(file, line, col)` / stable site ID for scalar numbers, colors, and string literals (zero overhead in release builds where sites compile to plain constants).
  - Extend `crates/hobel-cli/src/guard.rs` with a `syn`-based literal diff against the last compiled AST: if only literal values at registered sites changed, push `DevMessage::PatchLiterals` immediately; if structure, types, or expressions changed, fall through to existing `subsecond::HotFn` or restart.
- [x] Show inline reload status / compile error overlay in dev mode while preserving the last good UI state.

**Tests:**
- Unit tests in `crates/hobel-cli/src/guard_tests.rs` verifying literal-only diff detection, structural-change fallback, type-mismatch rejection, and multi-site edits.
- End-to-end test in `crates/hobel-cli/src/dev/tests.rs` measuring literal patch round-trip and verifying state preservation.

**Done when:** changing a spacing/color/string literal or asset file updates a running debug app without running `cargo`, and structural edits cleanly fall back to `HotFn`/restart.

## Slice 2 — Authenticated mobile dev transport (`adb reverse` + iOS USB)

**Goal:** bring the same live token/literal/asset/inspector loop to Android devices/emulators and iOS simulators/devices.

- [x] Extend `crates/hobel-cli/src/android.rs` for `hobel run -d android` and `hobel run -d <serial>`:
  - Select target device via `devices.rs`, set up `adb -s <serial> reverse tcp:<port> tcp:<port>`, inject per-session random dev token + build fingerprint via launch intent extras (debug builds only).
  - Clean up `adb reverse --remove` reliably on Ctrl-C, crash, or exit.
- [x] Reject mismatched build fingerprints cleanly with an actionable message ("app build out of date — rebuilding APK").
- [ ] Support unrooted physical Android devices (never require `adb root`).
- [x] Wire the same dev-channel framing for iOS simulator (`127.0.0.1`) and prepare the framing for USB `usbmuxd` tunneling on physical iPhones (where binary code patching is blocked by code signing, making literal/token/asset reload especially valuable).

**Tests:**
- Unit tests for device selection, build-ID mismatch handling, and tunnel teardown state machine (`hobel::machine`).

**Done when:** `hobel run -d android` connects to an emulator or physical device over `adb reverse`, streams logs/inspector data, and hot-reloads tokens/assets/literals without reinstalling the APK.

## Slice 3 — Cross-crate asset, permission, and Kotlin/Swift bridge metadata

- [x] Define an optional `[package.metadata.hobel]` schema in `Cargo.toml` (assets, Android permissions/Gradle deps/Kotlin sources, iOS Info.plist keys/Swift sources/frameworks) discovered via `cargo metadata` in `crates/hobel-cli/src/cargo_meta.rs`.
- [x] Merge metadata deterministically with clear conflict diagnostics (duplicate asset IDs, incompatible min-SDK, conflicting permissions) instead of silent overwrites.
- [x] Generate content-hashed asset manifests for desktop, web, Android, and iOS bundles.

## What not to do

- Never expose the dev hot-reload or patch socket on public network interfaces without explicit pairing and authentication.
- Never claim physical-iOS binary code patching via `subsecond` (blocked by iOS code signing); be explicit that physical iOS uses literal/token/asset reload or split-process dev mode.
- Never force an RSX/template macro onto Hobel view functions.
