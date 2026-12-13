---
document:
  type: "backlog-item"
  id: "B-0038"
  title: "Extract full Material You tonal palette on Android 12+"
  description: "Expose Android 12+ system Material You tonal color roles alongside Cx::accent() so themes can derive cohesive dynamic light and dark schemes"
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
  scope: ["crates/hobel/android/src/main/java/dev/hobel/HobelSystemPrefs.kt", "crates/hobel/src/platform/android/**", "crates/hobel-kit/src/tokens/**"]
---

## Current behavior

`HobelSystemPrefs.kt` reads only a single Android 12+ dynamic color (`android.R.color.system_accent1_600` in light mode or `system_accent1_200` in dark mode) and exposes it as `Cx::accent()`. Secondary/tertiary accents and neutral surface tones (`system_accent2_*`, `system_accent3_*`, `system_neutral1_*`, `system_neutral2_*`) are not read, and `Kit::from_palette` cannot automatically adopt the user's wallpaper-derived Material You tonal roles.

## Target behavior

- Read the core Android 12+ (`API 31+`) Material You system palette anchors (accent1/2/3 and neutral1/2 key tones) in `HobelSystemPrefs.kt` and expose an optional dynamic palette seed on `Cx` (returning `None` on older Android and non-Android platforms).
- Add a helper in `hobel-kit` to construct a `PaletteSeed` / `Kit` from that dynamic seed while preserving WCAG contrast guarantees and `forced-colors` precedence.

## Why it matters

Allows Hobel apps on Android 12+ to harmonize surfaces, tinted containers, and secondary accents with the user's system theme without requiring an AndroidX Material library dependency.
