---
document:
  type: "backlog-item"
  id: "B-0030"
  title: "Add Android-native stretch/clamp overscroll physics"
  description: "Support platform-appropriate Android clamping + Material stretch overscroll alongside Hobel's iOS rubber-band touch scroll"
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
  priority: "P2"
  scope: ["crates/hobel/src/runtime/scroll/**", "crates/hobel/src/el/scroll.rs", "crates/hobel/src/runtime/paint/**"]
---

## Current behavior

`TouchScroll` (`crates/hobel/src/runtime/scroll/touch.rs`) applies iOS-style rubber-band overscroll (`over * 0.55 / (1.0 + ...)`) and critically damped rebound unconditionally on every platform, including Android. There is no clamping scroll physics or Android 12+ Material stretch overscroll effect.

## Target behavior

- Add an explicit overscroll policy (e.g. `Overscroll::Auto` / `RubberBand` / `Stretch` / `Clamp`) on `ScrollSpec` (`crates/hobel/src/el/scroll.rs`), defaulting `Auto` to Material stretch on Android and rubber-band on Apple platforms.
- Implement Android clamping + non-linear edge stretch transform (respecting `Cx::is_reduced_motion()` by clamping without stretch) and velocity-matched fling deceleration, while keeping `PullToRefresh` drag handoff intact.

## Why it matters

Matches Android's native scroll feel instead of presenting iOS bounce physics on Android devices, while letting apps opt into either behavior explicitly.
