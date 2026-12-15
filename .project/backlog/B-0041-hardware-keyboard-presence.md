---
document:
  type: "backlog-item"
  id: "B-0041"
  title: "Expose live hardware-keyboard presence on Cx"
  description: "Report whether a physical keyboard is attached and update live on attach/detach so tablet and 2-in-1 views can switch between touch-first and keyboard-driven layouts"
  status: "open"
  revision: 1
  created_at: "2026-12-15T11:45:00+01:00"
  updated_at: "2026-12-15T11:45:00+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Tablet layouts that adapt when a hardware keyboard is attached or removed need a live platform signal"
      changes: ["Created"]
  kind: "feature"
  priority: "P3"
  scope: ["crates/hobel/src/runtime/**", "crates/hobel/src/platform/**", "crates/hobel/android/**", "ios/HobelView/**"]
---

# Expose live hardware-keyboard presence on `Cx`

## Current behavior

`Cx::touch_controls()` and `Cx::hover_none()` (`crates/hobel/src/runtime/cx.rs:62–90,361–371`, `crates/hobel/src/runtime/api/settings.rs:230–236`) report primary pointer capability and hover support, and `Cx::keyboard_inset()` reports soft-IME overlap. Neither distinguishes a touch-only tablet from the same tablet with a USB, Bluetooth, or magnetic keyboard attached, and attaching a hardware keyboard on Android or iPadOS does not necessarily change the primary pointer to hover-capable.

## Target behavior

- Expose `Cx::has_hardware_keyboard(&self) -> bool` (tracked like `touch_controls` so a live change re-runs views and invalidated memos) plus `Runtime::set_has_hardware_keyboard(&mut self, present: bool)` and `TestApp` helpers for deterministic headless tests.
- Populate and update it live per platform:
  - **Android** (`crates/hobel/android/src/main/java/dev/hobel/HobelActivity.kt`, `crates/hobel/src/platform/android/`): read `Configuration.keyboard != KEYBOARD_NOKEYS && Configuration.hardKeyboardHidden == HARDKEYBOARDHIDDEN_NO` on startup and in `onConfigurationChanged` (ensure `keyboard|keyboardHidden` are covered in `android:configChanges`), plus `InputManager.InputDeviceListener` for hot-plugged USB/Bluetooth keyboards that report `InputDevice.KEYBOARD_TYPE_ALPHABETIC`.
  - **iOS / iPadOS** (`ios/HobelView/`, `crates/hobel/src/platform/ios/`): read `GCKeyboard.coalesced != nil` and observe `GCKeyboardDidConnect` / `GCKeyboardDidDisconnect` notifications.
  - **Desktop** (Linux Wayland/X11, macOS, Windows): report `true` when an alphabetic keyboard capability/device is present (default `true` on desktop hosts; Wayland `wl_seat` capability updates live on 2-in-1 detachables where reported).
  - **Web (`wasm32`)** (`crates/hobel/src/platform/web/`): best-effort heuristic (default `true` when `(pointer: fine)` matches and `false` when coarse-only, upgrading to `true` when physical non-IME key events or `navigator.keyboard` indicate a hardware keyboard).

## Why it matters

Tablet and foldable workspaces often switch between a touch-first shell (larger targets, bottom tool docks, sheets) and a compact keyboard-and-shortcut workbench when a physical keyboard is attached or removed, without losing open tabs, scroll anchors, or drafts.
