# Android alarm engine

- `AlarmTime.kt` resolves civil and elapsed schedules; the caller supplies clock and boot identity.
- `AlarmOccurrence.kt` reduces token-checked ring events; run effects only after persisting the returned state. Snooze is committed only after the replacement is registered.
- `AlarmTransaction.kt` stages platform registrations against a durable journal. Call it on the serialized alarms worker; journal writes and removals must be atomic and durable.
- `AlarmEngine.kt`, `AlarmStorage.kt`, `AndroidAlarmScheduler.kt` and `HobelAlarmReceivers.kt` run cold and warm scheduling. `HobelAlarms` is the shared worker bridge and the service's occurrence interface.
- Device-protected records contain no labels or app IDs. Private mappings and reminders live only in credential-protected no-backup storage. Receiver work stays on `HobelRequests`' alarms worker.
