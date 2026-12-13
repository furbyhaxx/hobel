---
document:
  type: "backlog-item"
  id: "B-0032"
  title: "Expose Android foldable hinge and display-feature posture"
  description: "Report Android foldable hinge bounds, occlusion type, and half-opened/flat posture to Rust views for adaptive multi-pane layouts"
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
  scope: ["crates/hobel/android/**", "crates/hobel/src/platform/android/**", "crates/hobel/src/runtime/cx.rs"]
---

## Current behavior

`HobelActivity` (`crates/hobel/android/src/main/java/dev/hobel/HobelActivity.kt`) handles live split-screen and freeform resizes via `android:configChanges`, and `Cx::safe_area()` reports system bars and display cutouts. However, there is no foldable hinge, fold orientation, or tabletop/book posture API exposed to `Cx` or `hobel-kit::Scaffold`.

## Target behavior

- Expose a compact `DisplayFeature` / `FoldPosture` (`Flat`, `HalfOpened`) slice on `Cx` (empty on non-foldable platforms) carrying hinge rect in logical dp, orientation (`Vertical`/`Horizontal`), and whether the fold separates content.
- Populate it on Android (via reflection/optional Window Extensions or an opt-in AAR hook so Hobel's AndroidX-free default stays intact) and update live on configuration/layout changes.
- Document and verify two-pane avoidance around the hinge in `TestApp::tablet` / foldable test presets.

## Why it matters

Android tablets and foldables require hinge-aware layouts so content and dialogs do not split awkwardly across a physical crease or gap.
