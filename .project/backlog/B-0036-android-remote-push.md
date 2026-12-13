---
document:
  type: "backlog-item"
  id: "B-0036"
  title: "Add optional Android remote push notifications (FCM / UnifiedPush) companion seam"
  description: "Define an opt-in Android push notification backend in hobel-notify so apps can receive remote push tokens and background payloads without coupling core hobel to Play Services"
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
  scope: ["crates/hobel-notify/**", "crates/hobel/android/**"]
---

## Current behavior

`crates/hobel-notify/src/android.rs` implements local notifications, channels, permissions, and click callbacks, while `crates/hobel-notify/src/push/` only implements Web Push (`web.rs` and `machine.rs`). There is no Android remote push token registration or background push delivery seam (FCM or UnifiedPush).

## Target behavior

- Extend `hobel-notify::push` with an Android-compatible registration and delivery trait/bridge that stays free of mandatory Google Play Services in core `hobel`.
- Support an opt-in UnifiedPush receiver (pure Android intent broadcast, no Play Services) and document/provide a thin optional FCM `FirebaseMessagingService` adapter for Gradle/Play Store builds that forwards tokens and data messages into the same Rust callback.

## Why it matters

Remote push notifications are required by messaging, collaboration, and agent-notification mobile apps, and keeping the transport pluggable preserves Hobel's Play-Services-free core.
