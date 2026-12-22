---
document:
  type: "backlog-item"
  id: "B-0046"
  title: "Verify mobile gestures, live edits and physical frame cadence"
  description: "Verify the remaining physical-device and Apple build paths for the mobile journal."
  status: "open"
  revision: 1
  created_at: "2026-12-22T13:27:05+01:00"
  updated_at: "2026-12-22T13:27:05+01:00"
  created_by: "agent"
  updated_by: "agent"
  changelog:
    - revision: 1
      reason: "Track checks requiring a device or Apple toolchain"
      changes: ["Separate emulator and deterministic checks from hardware acceptance"]
  kind: "chore"
  priority: "P2"
  scope: ["crates/hobel/**", "crates/hobel-cli/**", "examples/mobile-lab/**", "scripts/ios-app"]
---

The Android 16 x86_64 emulator passed live edits, inspector gestures and state retention in
`examples/mobile-lab`. The sections motion audit covered 216 virtual frames. Windows debug
writes reached the first changed drawn frame within 100 ms across 30 warm samples.
These checks leave physical input thresholds, display timing and Apple packaging unverified.

- Run `hobel run -d <serial>` on an unrooted Android phone. Confirm that token, asset
  and registered literal edits preserve the process, selection, expanded record and scroll
  offset. Test interruption, reverse cleanup and relaunch. Check stylus threshold and pressure.
- On macOS, build an iOS app with a dependency asset, plist string, framework and Swift bridge.
  Run `hobel run -d simulator` and repeat the edits. Check Apple Pencil tilt, pressure and
  cancellation across foreground changes on an iPad. Physical iPhone reload still requires
  a separate paired USB bridge.
- Record physical 120 Hz presentation and input during mixed feed scrolling, header
  transitions and anchored popovers. Compare hit, focus and accessibility bounds.
  Report cold startup separately and retain outliers in warm edit-to-display measurements.
