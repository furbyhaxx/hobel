# Android alarm engine

- `AlarmTime.kt` resolves civil and elapsed schedules; the caller supplies clock and boot identity.
- `AlarmOccurrence.kt` reduces token-checked ring events; run effects only after persisting the returned state. Snooze is committed only after the replacement is registered.
- `AlarmTransaction.kt` stages platform registrations against a durable journal. Call it on the serialized alarms worker; journal writes and removals must be atomic and durable.
- These primitives are not an Android scheduler, storage implementation, receiver or `HobelAlarms` bridge. They do not by themselves arm alarms.
