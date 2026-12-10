---
document:
  type: "backlog-item"
  id: "B-0004"
  title: "Optional companion crates for specialized device APIs (Contacts, Calendar, Telephony, Health, NFC, BLE, Sensors)"
  description: "Keep specialized hardware/PIM APIs out of hobel core as opt-in companion crates using the Kotlin/Swift host seam"
  status: "open"
  revision: 1
  created_at: "2026-12-08T06:54:55+01:00"
  updated_at: "2026-12-08T06:54:55+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "recorded low-impact specialized device APIs out of core scope"
      changes: ["created"]
  kind: "feature"
  priority: "P3"
  scope: ["crates/**"]
---

## Current behavior

Hobel core covers general app platform APIs (storage, credentials, permissions, file/photo/folder pickers, camera, location, share, notifications, media, connectivity, biometrics) and provides an app-local Kotlin (`android/src`) and Swift (`ios/HobelView`) extension seam, but has no pre-built crates for Contacts, Calendar, Telephony (`TelecomManager`/`InCallService`), Health Connect/HealthKit, NFC, BLE GATT, or raw motion/proximity/compass sensors.

## Target behavior

Provide opt-in companion crates (outside default workspace members so ordinary apps pay zero permissions, manifest entries, or binary size) as concrete apps require them:
- PIM: Contacts (`ContactsContract` / `CNContactStore`), Calendar
- Telecom: Android `RoleManager` / `TelecomManager` / `InCallService` / `CallScreeningService`
- Hardware/Radio: NFC (`NfcAdapter`), BLE GATT, Motion/Proximity/Compass sensors (`SensorManager` / `CoreMotion`), Health Connect / HealthKit

## Why it matters

Keeps `crates/hobel` lean and privacy-minimal while giving specialized apps (dialers, fitness trackers, hardware companions) reusable native bindings.
