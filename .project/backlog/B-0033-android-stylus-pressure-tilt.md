---
document:
  type: "backlog-item"
  id: "B-0033"
  title: "Expose stylus tool identity, pressure, and tilt on Android"
  description: "Forward Android MotionEvent tool type, pressure, tilt, and orientation so drawing/annotation controls and pen slop work natively on Android tablets"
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
  priority: "P3"
  scope: ["crates/hobel/android/src/main/java/dev/hobel/HobelView.kt", "crates/hobel/src/platform/android/touch.rs", "crates/hobel/src/runtime/input/**"]
---

## Current behavior

`HobelView.kt` forwards only `x`, `y`, `pointerId`, `action`, `flags`, and `timeMs` into `nativeTouch` / `nativeTouchBatch` (`crates/hobel/src/platform/android/touch.rs`). `MotionEvent.getToolType` (`TOOL_TYPE_STYLUS`, `TOOL_TYPE_ERASER`), `getPressure`, `AXIS_TILT`, and `AXIS_ORIENTATION` are discarded, so Android pen contacts fall back to finger slop and cannot drive pressure/tilt-sensitive input (`ANDROID.md` lines 125–126).

## Target behavior

- Extract `toolType` (finger/stylus/eraser), `pressure`, `tilt`, and `orientation` (including batched historical samples) in `HobelView.kt` and thread them through `platform/android/touch.rs` into Hobel's pointer/touch events.
- Feed stylus identity into `GestureArena` (`PEN_SLOP = 4.0` pt) for parity with Windows `WM_POINTER` (`PLAN-0007`).

## Why it matters

Unlocks precise stylus interaction and drawing/note-taking apps on Android tablets and stylus phones without changing the single-pass touch pipeline.
