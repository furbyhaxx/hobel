---
document:
  type: "backlog-item"
  id: "B-0044"
  title: "Keep the Android playback clock stable across metadata updates"
  description: "Artwork and chapter updates can reset the system clock to an old position."
  status: "open"
  revision: 1
  created_at: "2026-12-20T20:41:24+01:00"
  updated_at: "2026-12-20T20:41:24+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "Artwork and chapter updates can reset the system clock to an old position."
      changes: ["Record evidence, reproduction steps and acceptance checks."]
  kind: "bug"
  priority: "P2"
  scope: ["crates/hobel/android/src/main/java/dev/hobel/HobelMediaService.kt", "crates/hobel-media/src/session.rs", "crates/hobel-media/src/session/**", ".agents/skills/hobel-mobile/**"]
---

# Keep the Android playback clock stable across metadata updates

## Evidence at 4be707e05

Source finding in `HobelMediaService.kt:101–136,402–445`. `setMetadata` and `setSkipIntervals` schedule `applyCurrentState`. It rebuilds PlaybackState using the last `currentPositionMs` and a fresh timestamp. Android extrapolates from that new timestamp. A client publishing only a chapter title or newly decoded art can move the notification clock backwards while audio keeps playing.

## Reproduction and target

Publish Playing at 30 s, rate 1.5. Advance a controlled elapsed clock by 8 s without publishing another position. Change artwork only. The extrapolated position should remain 42 s, not return to 30 s. Repeat with a skip interval change, a chapter title change, then service recreation. Compare position, update time and rate together in `adb shell dumpsys media_session`; the raw position alone is not the current time.

Keep metadata-only publication independent of the playback anchor or preserve the anchor’s elapsed-realtime timestamp. Publish status, rate, position and timestamp consistently even when main-thread work is delayed. An explicit backward seek must still win. Avoid requiring a per-frame timer or an app-side position write on every art change. Document the client contract in the mobile skill.

## Acceptance

Use deterministic clock tests at 0.5×, 1× and 1.5×, paused and stopped states, a backward seek immediately before a delayed art reply and a new item with a shorter duration. Check the Android notification and headset relative seek after a chapter transition with the display asleep. Compare the resulting position with the backend, allowing only the measured sampling delay. Confirm metadata and artwork still update while paused.
