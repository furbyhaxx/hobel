# Hobel Alarm Clock

An Android alarm clock built with Rust and Hobel Kit. It schedules and rings its own alarms; it does not open another clock app.

From this directory, with the Android SDK, NDK and Hobel CLI configured:

```sh
hobel run -d android
```

Use the home-screen controls to allow notifications and exact alarms. Full-screen access is separate: without it, Android may show a notification instead of the lock-screen activity. Use **Ring in one minute** to schedule a real one-minute alarm, then use Snooze or Dismiss in the app or on the system alarm controls.

**Add alarm** opens the editor. Enter a 24-hour time and a label, choose repeat days or leave all days clear for one occurrence, and select a sound and/or vibration. Check the next occurrence before saving. Snooze and auto-silence accept 1–60 minutes. Preview stops when you leave the editor or the app loses focus. The list shows the next occurrence, delivery outcome and warnings; use its switch to disable an alarm without deleting it. To change a one-minute alarm, delete it and schedule another.

Android controls the alarm volume, Do Not Disturb, notifications and lock-screen presentation. Exact access may be revoked and force-stopping the app can prevent scheduled delivery until it is opened again. Full-screen presentation is subject to Android and distribution policy. Never rely on this example as a wake-up clock without testing the target device, including a locked reboot. After reboot, private labels are not shown before unlock.

Run focused host tests after adding this package to the workspace:

```sh
cargo test -p android-alarm-clock --lib
```
