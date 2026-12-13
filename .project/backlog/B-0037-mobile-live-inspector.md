---
document:
  type: "backlog-item"
  id: "B-0037"
  title: "Forward live hobel inspect over Android and iOS dev tunnels"
  description: "Start Hobel's local idle-safe inspector on Android and iOS debug hosts and expose it to hobel inspect over the mobile dev tunnel"
  status: "open"
  revision: 1
  created_at: "2026-12-13T17:54:34+01:00"
  updated_at: "2026-12-13T17:54:34+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Created from RES-hobel-vs-flutter-mobile-android gap analysis"
      changes: ["Created"]
  kind: "feature"
  priority: "P1"
  scope: ["crates/hobel/src/inspector/**", "crates/hobel/src/platform/android/**", "crates/hobel/src/platform/ios/**", "crates/hobel-cli/src/**"]
---

## Current behavior

`RuntimeCore::start_inspector` (`crates/hobel/src/inspector/mod.rs`) is only invoked by the desktop window host (`crates/hobel/src/window/host.rs` lines 631–633 when `HOBEL_INSPECT=1`). Neither `platform/android/` nor `platform/ios/` starts the inspector server, so `hobel inspect` cannot attach to a running mobile app on an emulator or phone.

## Target behavior

- Enable the idle-safe inspector on Android and iOS debug builds (gated on a per-session dev token from the launch intent/environment, never listening unauthenticated on public interfaces).
- Bridge `hobel inspect` to the device over `adb forward`/`adb reverse` on Android (sharing the authenticated dev transport planned in `PLAN-0009`) and localhost/`usbmuxd` on iOS.
- Support `Snapshot`, `PickAt`, `Highlight`, `SetMotionScale`, and `RecordFrames` on mobile surfaces with zero idle redraws.

## Why it matters

Live tree, bounds, safe-area, a11y, and frame-timing inspection on real Android/iOS devices is essential for debugging mobile layout and performance issues without print-debugging and rebuilding APKs.
