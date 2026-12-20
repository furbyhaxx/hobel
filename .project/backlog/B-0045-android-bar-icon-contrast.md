---
document:
  type: "backlog-item"
  id: "B-0045"
  title: "Let apps choose Android system bar icon contrast independently of system theme"
  description: "Transparent system bars can put white icons on light content or black icons on dark content."
  status: "open"
  revision: 1
  created_at: "2026-12-20T20:41:24+01:00"
  updated_at: "2026-12-20T20:41:24+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "Transparent system bars can put white icons on light content or black icons on dark content."
      changes: ["Record evidence, reproduction steps and acceptance checks."]
  kind: "feature"
  priority: "P2"
  scope: ["crates/hobel/src/system_ui/**", "crates/hobel/src/platform/android/system_api.rs", "crates/hobel/android/src/main/java/dev/hobel/HobelActivity.kt", ".agents/skills/hobel-mobile/**"]
---

# Let apps choose Android system bar icon contrast independently of system theme

## Evidence at 4be707e05

`HobelActivity.kt:88–106` makes the bars transparent and selects both icon appearances from `Configuration.uiMode`. `crates/hobel/src/system_ui/mod.rs:24–36,76–81` and `platform/android/system_api.rs:174–178` expose visibility, not icon appearance. A consumer with an independent palette observed low-contrast icons on an API 37 emulator with opposite app and OS themes. Painting opaque safe-area strips works around this but breaks edge-to-edge artwork.

## Reproduce

Open a full-window screen with a fixed light surface under both bars. Switch the OS to dark while keeping the app light. Check clock, battery and three-button navigation contrast. Reverse light and dark, then use matching themes as controls. Include a screen with a light top and dark bottom.

## Target and acceptance

- Expose automatic, light-icon and dark-icon choices for each bar. Preserve the current default. Document that the Android light-appearance flag means **dark icons**. Keep this separate from hiding or revealing the bars.
- Apply changes on the UI thread, retain the chosen policy across configuration changes, rotation, immersive return and activity recreation, and restore automatic behavior on request. Preserve unrelated flags on pre-30 devices. Avoid redundant calls each frame.
- Test mapping and restoration in the runtime. Capture the theme matrix on API 37 and a supported pre-30 image with gesture and button navigation where available. Verify contrast, insets, IME and edge-to-edge content before and after rotation. Document limitations on other platforms in the mobile skill and verify existing desktop and web callers still build.
