---
document:
  type: "backlog-item"
  id: "B-0005"
  title: "Add Wear OS round-screen inset and compact layout support"
  description: "Expose round-screen shape/insets on Android Wear OS and provide a Wear-friendly layout helper in rune-kit"
  status: "open"
  revision: 1
  created_at: "2026-12-08T13:15:42+01:00"
  updated_at: "2026-12-08T13:15:42+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "recorded after live Wear OS wear-round 454x454 emulator QA showed Vulkan works cleanly while phone layouts clip at the round bezel"
      changes: ["created"]
  kind: "feature"
  priority: "P3"
  scope: ["crates/rune/src/platform/android/**", "crates/rune-kit/src/mobile/**"]
---

## Current behavior

Rune apps already boot and render on Wear OS (verified live on Android 35 `wear-round` `454×454@320` with Vulkan and zero crashes), but `Cx` does not expose `Configuration.isScreenRound` / chin insets, rotary crown events (`MotionEvent.AXIS_SCROLL` on `SOURCE_ROTARY_ENCODER`), or a watch-scaled list/scaffold preset in `rune-kit`, so phone layouts clip outside the inscribed circle on 227×227 dp round watches.

## Target behavior

- Forward Android `Configuration.isScreenRound` into `Cx::is_round_screen()` (and rotary encoder scroll into vertical scroll viewports) in `RuneView.kt` / `crates/rune/src/platform/android/`.
- Add a round-watch safe-inset helper (`0.14645 * diameter` inscribed square or curved list padding) and a compact watch layout mode in `rune-kit` so apps can opt into a clean Wear OS experience.

## Why it matters

Turns Wear OS from "boots and renders on Vulkan" into a first-class round-watch target without forcing every app to hand-compute inscribed-circle geometry.
