---
document:
  type: "backlog-item"
  id: "B-0040"
  title: "Add live screenshot, frame-burst capture, and input driving to hobel inspect"
  description: "Extend the authenticated live inspector protocol and CLI so desktop, Android, and iOS debug apps support in-process screenshot capture, image bursts, and pointer/key/semantic input driving without adb or OS workarounds"
  status: "open"
  revision: 1
  created_at: "2026-12-15T06:05:57+01:00"
  updated_at: "2026-12-15T06:05:57+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Capture missing live screenshot, burst, and interaction capabilities in hobel inspect"
      changes: ["Created"]
  kind: "feature"
  priority: "P1"
  scope: ["crates/hobel/src/inspector/**", "crates/hobel/src/window/**", "crates/hobel/src/platform/android/**", "crates/hobel/src/platform/ios/**", "crates/hobel-cli/src/**"]
---

# Add live screenshot, frame-burst capture, and input driving to `hobel inspect`

## Current behavior

- `crates/hobel/src/inspector/protocol.rs:7-16` only defines 7 requests: `Snapshot`, `PickAt`, `Highlight`, `Hover`, `SetMotionScale`, `RecordFrames` (timing metadata only, no pixels), and `GetFrame`.
- `crates/hobel-cli/src/ops.rs:107` (`hobel screenshot`) only runs a desktop binary headlessly (`crates/hobel/src/tooling/headless/capture.rs`, `crates/hobel/src/tooling/strip.rs`, `crates/hobel/src/tooling/script.rs`). It cannot attach to a running desktop window or to an Android/iOS device.
- Capturing screenshots or driving taps, swipes, text, and keys on a live Android emulator or device today falls back to external OS workarounds (`adb exec-out screencap`, `adb shell input`, `host-avd`, `uiautomator`) instead of working natively through `hobel inspect`.

## Target behavior

1. **Live screenshot capture (`Screenshot`):**
   - Add a `Screenshot` request to `crates/hobel/src/inspector/protocol.rs` (optional logical crop rect and scale/format metadata) that reads back the live app's rendered frame directly from Hobel's renderer on desktop, Android, and iOS debug/tooling hosts.
   - Perform PNG encoding off the UI thread on the inspector worker so the UI thread only copies/reads the GPU texture at a clean frame boundary.
   - Preserve idle safety: taking one screenshot renders or reads one frame without starting a continuous redraw loop.
   - Expose in `crates/hobel-cli/src/inspect.rs` as `hobel inspect [--device <serial>] --screenshot <out.png>` (and optionally allow `hobel screenshot --device <serial>` to route through the same authenticated inspector tunnel).

2. **Live frame-image burst capture (`RecordBurst` / `GetBurstFrame`):**
   - Support capturing a bounded burst of rendered frames (by frame count `max_frames` or `duration_ms`, plus a strict byte/RAM cap so mobile devices cannot OOM) paired with each frame's `FrameRecord` timing metadata (`t`, `cause`, `stages_ms`, `repainted`).
   - Support writing individual PNG frames to a directory or assembling a labeled contact-sheet strip (reusing `crates/hobel/src/tooling/strip.rs` logic) via `hobel inspect --burst <out-dir-or-strip.png> --frames <N> [--duration-ms <M>]`.
   - Keep GPU readback async/bounded and PNG compression off the UI thread so captured animation timing stays close to real behavior.

3. **Live input and semantic interaction (`Input` / `Action` / `Script`):**
   - Extend the inspector protocol to dispatch real interaction events into the running `RuntimeCore` on the UI thread across desktop, Android, and iOS:
     - Pointer/touch: tap, double-tap, long-press, move, drag/swipe (`from`, `to`, `steps`, `duration_ms`), scroll/wheel.
     - Keyboard/text: key press/release (using existing `crates/hobel/src/tooling/key_names.rs`), text commit/edit into focused `TextEdit`.
     - Semantic selectors & accessibility actions: target elements by `key`, `role`, `name`, or `text` (reusing `crates/hobel/src/test_harness/query.rs` semantics) so callers can tap or invoke actions without hardcoding pixel coordinates.
     - Script/flow execution: run a multi-step sequence (compatible with `crates/hobel/src/tooling/script.rs` verbs: wait/settle, tap, drag, type, key, snapshot, screenshot, burst) over one persistent inspector connection via `hobel inspect --tap`, `--swipe`, `--type`, `--key`, `--action`, or `--script <file>`.
   - Return structured results (resolved target bounds/key, settled state or timeout diagnostics listing active springs/timers) so agents can assert outcomes deterministically.

4. **Security and platform invariants:**
   - Debug/tooling builds only (`cfg(any(debug_assertions, feature = "tooling"))`); zero code, memory, or per-frame overhead in release builds.
   - Keep the existing loopback-only socket + mandatory per-session token auth (and Android's `android.permission.DUMP`-guarded `dev.hobel.HobelInspect` alias).
   - Never log injected text values, tokens, or screenshot bytes in `logcat` or stderr.
   - Keep `crates/hobel/src/inspector/server.rs` message/frame size limits explicit for binary/PNG payloads without weakening request-size bounds for untrusted JSON input.

## Why it matters

Developers and coding agents need one first-class, platform-agnostic way to inspect, capture (single shots and motion bursts), and drive a live Hobel app on desktop, Android emulators/phones, and iOS simulators/devices — with real Hobel widget/key addressing instead of brittle OS screenshot/tap workarounds.

## Acceptance

- Unit and integration tests cover protocol parsing, size/memory caps, semantic target resolution, PNG readback/burst encoding, and idle safety (0 redraws when idle before and after capture).
- Live end-to-end verification on a running **desktop** app and on a running **Android emulator** APK proves:
  - `hobel inspect -d <serial> --screenshot <png>` writes a valid PNG matching the live app state.
  - `hobel inspect -d <serial> --tap <key|x,y>` / `--type` / `--swipe` drives the app and mutates visible state verified by `--snapshot` and `--screenshot`.
  - `hobel inspect -d <serial> --burst <out>` captures multi-frame animation images during a live interaction without keeping the app redrawing once settled.
- CLI help, shell completions, `ANDROID.md`, `IOS.md`, `crates/hobel/src/inspector/AGENTS.md`, and bundled `.agents/skills/hobel*` are updated in the implementing commit.
