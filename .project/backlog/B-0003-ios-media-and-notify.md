---
document:
  type: "backlog-item"
  id: "B-0003"
  title: "Implement iOS native backends for hobel-media and hobel-notify"
  description: "Wire AVFoundation playback/recording in hobel-media and UNUserNotificationCenter in hobel-notify on iOS"
  status: "open"
  revision: 1
  created_at: "2026-12-08T06:54:55+01:00"
  updated_at: "2026-12-08T06:54:55+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "tracked as deferred while current milestone focuses on Android, Desktop, and Web"
      changes: ["created"]
  kind: "feature"
  priority: "P2"
  scope: ["crates/hobel-media/**", "crates/hobel-notify/**"]
---

## Current behavior

- `crates/hobel-media/src/{video,audio,recorder}/mod.rs` compile to `unsupported.rs` on `target_os = "ios"`, returning `PlayerState::Failed` / `Unsupported`.
- `crates/hobel-notify/src/lib.rs` compiles to a no-op stub on `target_os = "ios"` (`available() == false`).

## Target behavior

- Share macOS's `AVFoundation` (`AVPlayer`, `AVAudioRecorder`, `IOSurface` zero-copy `CVPixelBuffer`) and `UNUserNotificationCenter` implementations on iOS (`target_os = "ios"`), plus iOS `MPNowPlayingInfoCenter` / `MPRemoteCommandCenter` for `MediaControls`, and verify on an iOS Simulator/device on macOS.

## Why it matters

Required for full iOS parity with Android, Desktop, and Web once iOS becomes an active test target.
