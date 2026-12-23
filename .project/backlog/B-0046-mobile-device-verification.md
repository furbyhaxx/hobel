---
document:
  type: "backlog-item"
  id: "B-0046"
  title: "Verify mobile gestures, live edits and physical frame cadence"
  description: "Verify the remaining physical-device, older-Android and Apple build paths for the mobile journal, media session and system bars."
  status: "open"
  revision: 2
  created_at: "2026-12-22T13:27:05+01:00"
  updated_at: "2026-12-22T23:55:10+01:00"
  created_by: "agent"
  updated_by: "agent"
  changelog:
    - revision: 2
      reason: "Carry the media session and system bar checks an emulator cannot settle"
      changes: ["Added handset audio, headset key and pre-30 system bar checks"]
  kind: "chore"
  priority: "P2"
  scope: ["crates/hobel/**", "crates/hobel-cli/**", "crates/hobel-media/**", "examples/mobile-lab/**", "examples/android-gallery/**", "scripts/ios-app"]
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

The API 37 phone emulator passed the Media session and System bar icons pages of
`examples/android-gallery`: focus grant, denial during a ringing call and retry, pause and resume
around a call, a user pause during a call, the playback clock across artwork, chapter and skip
interval changes, media keys with the display asleep, and the icon choices in gesture and
three-button navigation, landscape, immersive mode and after activity recreation.

- On a handset, play from the Media session page and take a real call. Listen for the pause,
  and for the resume at the paused position when the call ends. Repeat with a pause during the
  call and with headphones unplugged. Start a second media app and confirm the tone stops.
- Press a headset's skip button with the display asleep after a chapter change. Compare the
  lock-screen position with the page.
- Run the System bar icons page on an Android 8 to 10 image or device, in gesture and button
  navigation. Those versions set the icon flags through the legacy view flags, which only a
  unit test covers so far.
