---
document:
  type: "backlog-item"
  id: "B-0035"
  title: "Support wide-gamut (Display P3) surfaces on Android"
  description: "Enable App::wide_color on Android API 26+ devices that support wide color gamut instead of restricting wide_color to macOS"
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
  scope: ["crates/hobel/src/window/surface.rs", "crates/hobel/src/platform/android/surface.rs", "crates/hobel/android/src/main/java/dev/hobel/HobelActivity.kt"]
---

## Current behavior

`select_surface_format` (`crates/hobel/src/window/surface.rs` line 311) restricts `allow_wide_color` to `cfg!(target_os = "macos")`, and `AndroidSurface::configure_surface` (`crates/hobel/src/platform/android/surface.rs`) always configures with `wide_color: false`. `HobelActivity` never sets `ActivityInfo.COLOR_MODE_WIDE_COLOR_GAMUT`.

## Target behavior

- When `App::wide_color(true)` is requested on an Android device whose display and Vulkan swapchain support wide gamut (`Display.isWideColorGamut` + `Rgba16Float` / Display P3 colorspace), set `window.colorMode = ActivityInfo.COLOR_MODE_WIDE_COLOR_GAMUT` and configure the `wgpu` surface accordingly, falling back cleanly to sRGB when unsupported.

## Why it matters

Lets Hobel's OKLCH wide-gamut colors (`Color::oklch_wide`), photography previews, and vibrant themes render accurately on modern OLED Android phones.
