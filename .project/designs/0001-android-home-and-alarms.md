---
document:
  type: "design"
  id: "DESIGN-0001"
  title: "Android home screen and alarms in Hobel"
  description: "Launcher shortcuts, home widgets and an independent alarm clock that rings before first unlock."
  status: "draft"
  revision: 2
  created_at: "2026-12-12T20:39:27+01:00"
  updated_at: "2026-12-12T21:03:46+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 2
      reason: "The app must own the complete alarm lifecycle, even before first unlock"
      changes: ["Specify exact scheduling, Direct Boot, ringing, concurrent alarms, lock-screen controls and recovery"]
---

# Android home screen and alarms in Hobel

Let a Rust app offer **New session**, reopen recent sessions, show a resizable card and run its own **alarm clock**. The app schedules, rings, vibrates, snoozes and dismisses alarms under its own identity. It needs neither a running Hobel window nor another clock app.

This is a proposal. The examples below are drafts for app authors, not available APIs. They use fictional gallery data. Android controls menu size, ordering within its ranking rules, pin confirmation and notification presentation.

## What the user sees

| Gesture | Expected result | If the target is gone |
|---|---|---|
| Hold the app icon, tap **New session** | Open a blank composer. Leave the previous draft intact. | Always available on a supporting launcher, even before first app launch. |
| Tap **Orchard**, a recent or pinned session | Open that session after checking the current account. | Show the session list with “Session unavailable”. Disable stale pins. |
| Add **Recent sessions** from Widgets | Show a title and action. A larger card adds recent rows. Each row opens its session. | Show a localizable empty state with **Open app**. |
| Schedule **Review notes** | Android posts a reminder even after normal process death. Tapping it opens the matching reminder. | Explain denied access or a blocked channel. Never claim a notification was seen. |
| Set **Wake up** for 07:15 | Show the next occurrence in the app and Android's next-alarm surface. Ring even after process death or reboot before unlock. | If exact access is missing, show **Not armed** and how to grant access. |
| Tap **Snooze 10 min** or **Dismiss** on the lock screen or notification | Silence the current occurrence and either schedule its snooze or end it. Leave the next repeating occurrence intact. | A stale button cannot silence a newer alarm. |

“New session” is a good static action; a screenshot cannot reveal whether another app used static or dynamic shortcuts. The system supplies the widget picker and launcher controls such as uninstall. Hobel should not draw a replica of that menu.

## What already works

| Evidence in this checkout | Consequence |
|---|---|
| `scripts/android_app.py` (`manifest_for`, `compile_host`), `scripts/android-manifest.xml` and `crates/hobel/android/build.gradle.kts` | Minimum API 26, generated target 35, optional AAR compile SDK 36. The script compiles Kotlin against `android.jar` before linking resources. There is no generated app `R` class on that classpath. |
| `crates/hobel-cli/src/{android,build_cmd}.rs`, `scripts/test_android_app.py` | The installed CLI embeds the Python driver. Generate resources there, beside staged launcher icons, using the final package ID. Keep direct script builds working. |
| `crates/hobel/src/lib.rs`, `src/background.rs` under that crate | `shortcuts` already means keyboard shortcuts. `background` runs deferrable periodic jobs at intervals of at least 15 minutes. Neither is the right API for launcher actions or timed reminders. |
| `HobelActivity.kt`, `crates/hobel/src/platform/android/links.rs`, `crates/hobel/src/open_url/incoming.rs` | `ACTION_VIEW` already reaches `App::on_open_url` on launch and reuse. The first listening page receives it. Auth callbacks have first refusal. The current activity also forwards on recreation. |
| `HobelNotify.kt` and `crates/hobel-notify/src/android_payload.rs` | Existing notification channels, immutable content intents and click decoding work through an attached host. A cold receiver needs the posting code with an application context and no JNI startup. |
| `HobelJobService.kt`, `crates/hobel/src/platform/android/host/mod.rs` | Job bootstrap checks the job handler and may call the app entry. A widget resize or alarm must not run that entry, create a surface or depend on a job registration. |

Research checked 2026-12-12. `javap` on Android SDK 35 confirmed the framework methods for dynamic publication, both pin requests, widget resize/restore, responsive `RemoteViews` and exact/idle alarm scheduling. A Kotlin/JVM probe confirmed the Zurich date cases below. These checks establish signatures and time arithmetic only. Launcher, reboot, idle and permission behavior still need device tests.

## Architecture

```text
Hobel.toml -> CLI -> embedded Android packager -> manifest + resources + provider classes
Rust app -> feature JNI bridge -> Android framework services
                                -> private widget snapshots / alarm records
launcher tap -> explicit VIEW -> HobelActivity -> App::on_open_url
reminder -> private receiver -> notification -> user tap -> hobel_notify::on_click
setAlarmClock -> private receiver -> ringing service -> alarm audio + vibration
                                   -> notification / lock-screen activity -> snooze or dismiss
resize / restore -> provider -> saved snapshot -> RemoteViews -> launcher
```

Use `hobel::app_shortcuts`, `hobel::home_widgets` and `hobel::alarms`. Follow `background` with public, host-testable Rust models and typed `Unsupported` on other targets and headless hosts. Keep the platform bindings under `platform/android/bridge`. No new fields on app specs, no changes to keyboard shortcuts or runtime clocks.

Use builders and non-exhaustive result enums. Mutations that touch storage or Binder take an owned request and a `FnOnce(Result<T, Error>) + Send + 'static` reply. Queue bounded work off the UI thread. Complete once, including `Busy`, `Unsupported`, invalid input, missing component, denied access or platform failure. Release locks before invoking callbacks. A UI caller posts results through its `AppHandle`.

Each feature owns its queue and request tickets. Use `enum State`, `step` and effects for pending UI requests, supersession and stale results. Keep only application context for ongoing work. Check the resumed activity on the main thread for settings and pin prompts. No automatic prompts, timer retries or polling. Cold Android callbacks use bounded local work, `goAsync()` when needed and `finish()` in `finally`, including queue rejection. Never wait for the app or network.

### Build once, opt in per app

Proposed `Hobel.toml` for the gallery. Labels and icons are normal app resources. The first scheme matches the existing gallery filter. The dedicated clock example enables `alarm_clock` and `full_screen_alarms` without the reminder options.

```toml
[app]
id = "dev.hobel.gallery"
name = "Hobel Gallery"
schemes = ["hobel-gallery"]

[app.capabilities]
alarms = true
exact_alarms = true
alarm_clock = true

[[build.android.shortcuts]]
id = "new"
label = "@string/new_session"
icon = "@drawable/ic_new_session"
url = "hobel-gallery://home/new"

[[build.android.widgets]]
id = "sessions"
label = "@string/recent_sessions"
empty = "@string/open_app"
url = "hobel-gallery://home/list"
```

Default to no entries and all capabilities off. `alarms` enables notification reminders. `exact_alarms` opts reminders into exact timing and requires `alarms`. `alarm_clock` works independently and always requires exact timing. Either scheduler includes `POST_NOTIFICATIONS`, `WAKE_LOCK`, `RECEIVE_BOOT_COMPLETED` and private recovery receivers. Both exact paths share one `SCHEDULE_EXACT_ALARM` declaration. A dynamic-only app needs a routable launcher, no alarm or widget declarations.

`alarm_clock` adds `VIBRATE`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_SYSTEM_EXEMPTED`, the private ringing components and a bundled alarm tone. `full_screen_alarms` requires `alarm_clock` and adds `USE_FULL_SCREEN_INTENT`. Reserve that option for qualifying alarm apps. Document [Play's foreground service and full-screen declaration requirements](https://support.google.com/googleplay/android-developer/answer/13392821) and [restricted exact alarm policy](https://support.google.com/googleplay/android-developer/answer/16558241). Do not inject restricted `USE_EXACT_ALARM` into other apps.

Pass each validated table as a JSON object through repeatable driver arguments `--app-shortcut` and `--home-widget`. Supply booleans with `--alarms`, `--exact-alarms`, `--alarm-clock`, `--full-screen-alarms`. The driver validates direct invocations too. This keeps one user config and the script's Python 3.10 support. Generate in staging only. Never interpolate labels or URLs into Kotlin source.

Static and provider IDs use `[a-z][a-z0-9_]{0,47}`. Reject duplicates, unknown keys, non-resource labels/icons, incompatible launcher declarations and conflicts with existing resources or metadata. Merge identical entries once. Resolve final package, launcher class and scheme after flavor selection. Verify matching `VIEW` filters without widening a custom manifest. Include a manual XML/Kotlin recipe for Gradle hosts using the same AAR classes and resources.

### Open a route safely

Use explicit intents to the chosen app activity. The gallery accepts exactly `hobel-gallery://home/new`, `.../list` and `.../session/<opaque-id>`. Validate the whole URI, reject credentials, query, fragment, extra segments and encoded separators. Keep this namespace apart from OAuth and file routes. Recheck authorization in the app. Treat exported activities and notification extras as untrusted. Opening a composer does not create a record or send a message.

Forward a fresh launch once and each `onNewIntent` once. Track consumption across activity recreation using saved state and the current intent; do not deduplicate by URL or block a real second tap. Preserve queued startup delivery, auth handling, shares and notification clicks. A restored screen rebuilds from app state, not by replaying the launch action.

For [pending intents](https://developer.android.com/reference/android/app/PendingIntent), extras do not distinguish otherwise equal intents. Use explicit components, immutable intents and separate action/data namespaces. For widget taps with identical destination URLs assign distinct, stable request codes per live instance and slot. Invalidate retired intents. Never relay a caller-provided intent, flags, grants or component. Follow Android's [activity launch rules](https://developer.android.com/guide/components/activities/secure-bal); a receiver never opens the app on its own.

## Publish shortcut actions

The [shortcut guide](https://developer.android.com/develop/ui/views/launch/shortcuts/creating-shortcuts) distinguishes manifest shortcuts from runtime shortcuts and pins. Declare `android.app.shortcuts` on the launcher activity, with `@xml/hobel_shortcuts`, literal IDs and resource labels. Static actions work before Rust has run.

Android sets `NEW_TASK | CLEAR_TASK` on the first static intent. Point it at a dedicated no-display activity with empty `taskAffinity`, excluded from Recents, as described in [Manage shortcuts](https://developer.android.com/develop/ui/views/launch/shortcuts/managing-shortcuts). Map only declared IDs to packaged routes. Construct a fresh explicit `VIEW` to the launcher with `NEW_TASK | CLEAR_TOP | SINGLE_TOP` and finish immediately. Verify the old task survives. Dynamic actions go directly to the app with the same navigation flags.

Example generated `res/xml/hobel_shortcuts.xml` for the gallery. The forwarding activity reads the action ID, never a destination supplied by the launcher. Its own manifest metadata maps `hobel.static.new` to `hobel-gallery://home/new`.

```xml
<shortcuts xmlns:android="http://schemas.android.com/apk/res/android">
    <shortcut android:shortcutId="hobel.static.new"
        android:shortcutShortLabel="@string/new_session"
        android:icon="@drawable/ic_new_session">
        <intent android:action="hobel.static.new"
            android:targetPackage="dev.hobel.gallery"
            android:targetClass="dev.hobel.HobelShortcutActivity" />
    </shortcut>
</shortcuts>
```

Proposed Rust call from the gallery after loading authorized sessions:

```rust
use hobel::app_shortcuts::{self, Action};

let recent = [ ("a7", "Orchard"), ("b2", "Field notes"), ("c9", "Sketches") ]
    .into_iter()
    .map(|(id, title)| Action::new(id, title, format!("hobel-gallery://home/session/{id}")))
    .collect();
app_shortcuts::publish(recent, |result| eprintln!("{result:?}"));
```

Call `app_shortcuts::request_pin("a7", reply)` only from a separate user gesture after publication. `Action` takes an opaque stable ID, short label and route, plus optional long label and drawable name. The default icon is the app icon. Prefix runtime IDs with `hobel.dynamic.`; static IDs use `hobel.static.`. Never expose credentials or sensitive conversation titles. Offer generic labels for private sessions.

- `publish` replaces only Hobel's ranked dynamic list. Inspect [ShortcutManager](https://developer.android.com/reference/android/content/pm/ShortcutManager) for manifest and foreign counts per activity. Take the ordered prefix that fits, return published and omitted IDs. The launcher may display fewer. Never use package-wide `setDynamicShortcuts` over another publisher's entries or round-trip queried icons.
- Serialize diffs. Drop obsolete owned IDs with `removeDynamicShortcuts`, then `addDynamicShortcuts` for changes with sequential ranks. Report partial application and actual state if throttled between calls. Coalesce newer lists, finish replaced requests as `Superseded`. Retry the latest on foreground or explicit refresh. Locked users and rate limits are distinct outcomes.
- Removing an item from recents preserves its pin. Provide `update` for pinned-only labels/icons, `disable` for deleted or signed-out targets, `enable` after authorization and `report_used` after a successful action. Refresh localized labels and republish on account, locale and restore changes. A pin request returns `Requested` or an error; only a confirmed pin or later query proves acceptance. No promise of a rejection callback.

## Show a home widget

Use a small Rust card model backed by Android [RemoteViews](https://developer.android.com/reference/android/widget/RemoteViews). A launcher hosts a restricted view tree in its process. An `El` or GPU surface cannot move there. [Glance](https://developer.android.com/develop/ui/compose/glance) still produces RemoteViews and adds Compose/AndroidX to the Gradle-free host. A full-card bitmap loses native text scaling and individual controls and costs bitmap memory.

```text
Compact                       Expanded
Recent sessions               Recent sessions
[New session]                 [Orchard]
                              [Field notes]
                              [Sketches]
                              [New session]
```

```rust
use hobel::home_widgets::{self, Card};

let card = Card::new("Recent sessions", "New session", "hobel-gallery://home/new")
    .row("Orchard", "hobel-gallery://home/session/a7")
    .row("Field notes", "hobel-gallery://home/session/b2")
    .row("Sketches", "hobel-gallery://home/session/c9");
home_widgets::publish("sessions", card, |result| eprintln!("{result:?}"));
```

`publish` updates the kind's default even with no instances. `instances(kind)` lists current IDs and sizes; `publish_instance` overrides one live ID. `clear_instance` returns it to the default. `clear(kind)` removes the default and overrides and redraws safe empty content on sign-out. `request_pin(kind)` uses the launcher's [widget pin flow](https://developer.android.com/develop/ui/views/appwidgets/discoverability). Manual placement remains available without pin support. All operations take the reply described above.

Example `res/xml/hobel_widget_sessions.xml`. `initialLayout` must be useful even when no snapshot exists. Use a localized empty layout and a preview with fictional data.

```xml
<appwidget-provider xmlns:android="http://schemas.android.com/apk/res/android"
    android:initialLayout="@layout/hobel_widget_empty"
    android:previewLayout="@layout/hobel_widget_preview"
    android:minWidth="120dp" android:minHeight="96dp"
    android:resizeMode="horizontal|vertical"
    android:widgetCategory="home_screen"
    android:updatePeriodMillis="0" />
```

| Decision | Behavior |
|---|---|
| Registration | Generate one stable, non-exported `AppWidgetProvider` subclass per kind, `APPWIDGET_UPDATE` and `android.appwidget.provider` metadata, picker label, preview, initial layout, `home_screen`, both resize axes and `updatePeriodMillis=0`. Use the kind ID, never table order, in class names. |
| Layout | Ship namespaced XML templates under the host's `src/main/res`. Include them in script builds that select widgets and in the AAR. Resolve fixed resource names against the installed package, keep them through [resource shrinking](https://developer.android.com/topic/performance/app-optimization/customize-which-resources-to-keep), fail explicitly if absent. Persist symbolic names, never numeric resource IDs. |
| Sizing | Start with compact 120 × 96 dp and expanded 220 × 256 dp as design targets. Use [responsive size maps](https://developer.android.com/develop/ui/views/appwidgets/layouts) on API 31+, conservative options-based selection on API 26–30 and compact for unknown sizes. Use `sp`, start/end alignment, night resources, accessible labels and at least 48 dp click targets. Hide whole rows before clipping actions at large font scales. |
| Content | Title, primary action and up to three linked rows. Reject overflow. Use a fresh full update on change, size change or restore. Hidden rows lose text and actions. No bitmap cache, arbitrary view DSL or animation loop. |
| Lifecycle | A [provider](https://developer.android.com/reference/android/appwidget/AppWidgetProvider) reads a versioned private snapshot on a worker. Update on add, resize, app publish, locale change and restore. Resolve live IDs again before applying. Delete overrides and tap tokens on removal. On restore remap paired IDs if data exists, otherwise reset to default/empty. Signal restore completion where supported. |

Store snapshots atomically in credential-protected, no-backup storage. Use a per-kind revision and serialize mutations including deletion. A stale update cannot resurrect a removed instance or a signed-out account. Bound by declared kinds, live IDs, three rows and 16 KiB UTF-8 per card. Drop orphaned overrides on reconciliation. A corrupt snapshot renders the packaged safe state and reports a diagnostic without content.

Do not schedule periodic refresh by default. Android's [update rules](https://developer.android.com/develop/ui/views/appwidgets/advanced) impose a 30-minute minimum on provider polling. For data sync, let the app publish from an existing `background::on_run` worker after attaching the bridge to the job's application context. A receiver only repaints cached data.

## Run an independent alarm clock

Use Android's [setAlarmClock](https://developer.android.com/reference/android/app/AlarmManager#setAlarmClock(android.app.AlarmManager.AlarmClockInfo,%20android.app.PendingIntent)) for every wake-up and snooze. Android wakes the device and dispatches the app's own pending intent. The app owns playback and all controls. The notification presents controls; posting it never counts as ringing.

The standalone example's `Hobel.toml`:

```toml
[app]
name = "Hobel Alarm Clock"
id = "dev.hobel.alarmclock"

[app.capabilities]
alarm_clock = true
full_screen_alarms = true
```

```rust
use hobel::alarms::{self, AlarmClock, Tone, When};
use std::time::Duration;

let wake = AlarmClock::new("morning", When::daily_local(7, 15), "Wake up")
    .tone(Tone::Bundled("morning_bell"))
    .vibrate(true)
    .snooze_for(Duration::from_secs(10 * 60))
    .ring_for(Duration::from_secs(15 * 60));
alarms::arm(wake, |result| eprintln!("{result:?}"));
```

`arm` returns the stable ID, next trigger, enabled state and any presentation warnings after durable registration. `list` returns definitions, active occurrences and recent outcomes. `set_enabled` disables without deleting. `cancel(id)` deletes and stops all live occurrences of that definition. Edits replace a schedule only after the new one is armed. A failed replacement keeps the old one and says which time is still active.

Use `When::at`, `daily_local` and `weekly_local` for clocks. A weekly rule takes a non-empty weekday set. `after` is also available for a countdown: convert the remaining duration to a wall-clock trigger for `setAlarmClock` and retain the elapsed deadline for clock changes. Validate time and nonempty output (tone, vibration or both). Support system alarm sound, bundled tones and vibration-only. Snooze is configurable from 1 to 60 minutes; auto-silence from 1 to 60 minutes. These are product choices, not Android limits.

### Set, inspect and wake

1. The Rust editor shows time, repeat days, label, sound preview, vibration, snooze interval, auto-silence and an enabled switch. Show the computed next date and time before saving. Stop previews on navigation, focus loss or a real ring. List enabled, disabled, snoozed and missed alarms separately from reminders.
2. Check `exact_access` on API 31+, including immediately before arming. Catch a racing `SecurityException`. Return `ExactAccessRequired` without registering an inexact alternative. `open_exact_settings` is user initiated. Reconcile on return, grant broadcast, reboot, app update and foreground. Revocation can terminate the process and cancel pending exact alarms. Show **Not armed** until a fresh registration succeeds.
3. Check notification access and channel availability independently. Require visible controls when first arming. Explain a muted alarm stream, missing vibrator or limited lock-screen visibility. `full_screen_access` and `open_full_screen_settings` use [canUseFullScreenIntent](https://developer.android.com/reference/android/app/NotificationManager#canUseFullScreenIntent()) and `ACTION_MANAGE_APP_USE_FULL_SCREEN_INTENT` on API 34+. Missing full-screen access limits presentation only. Recheck on resume. No silent switch to a reminder.
4. Build `AlarmClockInfo(triggerMillis, showIntent)` with a read-only [show intent](https://developer.android.com/reference/android/app/AlarmManager.AlarmClockInfo) into the app's alarm detail screen. Gate private details and editing behind unlock. Use a different immutable explicit broadcast for the firing operation. Each URI contains only opaque identity, generation, occurrence and attempt. Persist the authoritative schedule before acknowledging success. Use the same staged replacement and cancellation rules as below.

### Ring with the phone locked

The clock runs entirely inside the app's Android host while the Rust UI is absent. The boot receiver, fire and control receivers, service and ring activity are non-exported and `directBootAware`. Keep the normal activity, shares, widgets and credentials out of Direct Boot. The `Application` must start safely before unlock, including in custom AAR hosts.

Alarm-only manifest example for the full-screen build. Merge these declarations alongside the normal launcher. A custom Gradle host supplies its own application ID and SDK settings. Keep the clock's `showIntent` separate from the full-screen intent: the former opens app details after unlock, the latter displays only active controls.

```xml
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="dev.hobel.alarmclock">
    <uses-sdk android:minSdkVersion="26" android:targetSdkVersion="35" />
    <uses-permission android:name="android.permission.SCHEDULE_EXACT_ALARM" />
    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
    <uses-permission android:name="android.permission.RECEIVE_BOOT_COMPLETED" />
    <uses-permission android:name="android.permission.WAKE_LOCK" />
    <uses-permission android:name="android.permission.VIBRATE" />
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE" />
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_SYSTEM_EXEMPTED" />
    <uses-permission android:name="android.permission.USE_FULL_SCREEN_INTENT" />
    <application>
        <receiver android:name="dev.hobel.alarms.HobelAlarmBootReceiver"
            android:directBootAware="true" android:exported="false">
            <intent-filter>
                <action android:name="android.intent.action.LOCKED_BOOT_COMPLETED" />
                <action android:name="android.intent.action.BOOT_COMPLETED" />
                <action android:name="android.intent.action.MY_PACKAGE_REPLACED" />
                <action android:name="android.intent.action.TIME_SET" />
                <action android:name="android.intent.action.TIMEZONE_CHANGED" />
                <action android:name="android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED" />
            </intent-filter>
        </receiver>
        <receiver android:name="dev.hobel.alarms.HobelAlarmReceiver"
            android:directBootAware="true" android:exported="false" />
        <receiver android:name="dev.hobel.alarms.HobelAlarmControlReceiver"
            android:directBootAware="true" android:exported="false" />
        <service android:name="dev.hobel.alarms.HobelAlarmService"
            android:foregroundServiceType="systemExempted"
            android:directBootAware="true" android:exported="false" />
        <activity android:name="dev.hobel.alarms.HobelAlarmActivity"
            android:taskAffinity="" android:excludeFromRecents="true"
            android:directBootAware="true" android:exported="false" />
    </application>
</manifest>
```

- **Before unlock:** use [device-protected storage](https://developer.android.com/privacy-and-security/direct-boot) via `createDeviceProtectedStorageContext()`. Store only random IDs, revision, civil rule, next trigger, elapsed/boot anchors, active attempt, output settings, snooze and timeout. No user label, account, URL, keys or external media paths. Keep the private ID mapping and label in credential-protected storage. Exclude both from backup. Join by opaque ID and revision after unlock. Missing private details never invalidate a valid wake-up.
- **Restart:** `LOCKED_BOOT_COMPLETED` re-arms future clocks immediately from the device store. Reconcile an overdue clock within a proposed five-minute grace period by registering a fresh near-future `setAlarmClock` occurrence, once. Mark older occurrences missed. Never start playback from a boot broadcast. `BOOT_COMPLETED` joins private details and recovers reminders without registering the same clock twice. Reconcile time and zone changes while locked too.
- **Fire:** validate the token and persist `Starting` on a serialized worker. Use a short bounded wake lock for the receiver-to-service transition. Start `HobelAlarmService` immediately under the [user-requested exact alarm exemption](https://developer.android.com/develop/background-work/services/fgs/restrictions-bg-start). Promote it before player setup or audio focus. Use `systemExempted` for [continuing actual exact alarms, including haptics](https://developer.android.com/about/versions/14/changes/fgs-types-required#system-exempted) on API 34+, ordinary foreground promotion below. Check eligibility and handle promotion failure. Never use this service for reminders, sync or media playback.
- **Sound:** request transient audio focus with `AudioAttributes.USAGE_ALARM` and use the same attributes on a looping local player. A missing or unreadable chosen tone uses the bundled, direct-boot-readable bell and records the reason. Never turn a deliberate vibration-only choice into sound. Use alarm-classified vibration with version-appropriate APIs. Respect volume, audio routing, focus and Do Not Disturb. Never raise global volume or bypass policy. Pause on transient loss, resume only for a still-live token, and abandon on permanent loss. Keep selected haptics and controls available if audio fails.
- **Observe:** [Android 17 background audio rules](https://developer.android.com/about/versions/17/changes/bg-audio) can silently suppress playback. Maintain the foreground service while ringing, use exact access and alarm usage, and verify actual output. Track requested playback, player start, focus loss, blocked output and service errors distinctly. Neither a successful player call nor a notification proves audibility.

### Controls and accessibility

```text
                 07:15
                  Alarm

           [ Snooze 10 min ]

               [ Dismiss ]
```

The service posts an ongoing `CATEGORY_ALARM` notification with immediate foreground presentation where supported. Create a high-importance channel with no built-in sound or vibration so the service owns one loop. Use a direct activity pending intent for content and [full-screen presentation](https://developer.android.com/develop/ui/views/notifications/time-sensitive) when allowed. Android may show heads-up controls instead, especially while unlocked. Never start an activity directly from the background receiver.

Use a small native `HobelAlarmActivity` with `setShowWhenLocked` and `setTurnScreenOn` (window flags on API 26). Show the generic label while locked, localized time, large separated Snooze and Dismiss buttons and the number of other active alarms. Support TalkBack, large fonts, RTL, orientation changes and dark mode. No unlock, network, GPU or Rust startup required. Back hides the activity without dismissing. Do not dismiss the keyguard or expose the normal app over it.

Notification buttons, the ring screen and Rust `snooze(occurrence, reply)` / `dismiss(occurrence, reply)` submit the same token-checked commands. Keep the launcher entry able to recover active controls if a notification is swiped away. If notification permission is revoked after arming, Android may [hide foreground service notices](https://developer.android.com/develop/ui/views/notifications/notification-permission). Continue the requested bounded alarm where the system permits, record the control limitation, expose controls immediately on app open and enforce auto-silence. Never promise a full-screen launch.

### One state machine per occurrence

Keep a single serialized Kotlin reducer for cold and warm actions, with explicit states, input events and returned effects. Rust consumes snapshots and posts commands; it never races a second scheduler. A recurring definition owns a separate next calendar occurrence. Arm it when the current occurrence fires, independently of snooze. Use the intended local date to avoid duplicate occurrences after clock edits.

| State and event | Durable transition and effect |
|---|---|
| `Armed` or `Snoozed` + matching fire | Enter `Starting` once, persist the hard stop deadline, ensure the next repeat, start the service. Ignore stale and duplicate deliveries. |
| `Starting` + service ready | Enter `Ringing` with the output owner and elapsed deadline. A late ready callback after cancellation releases resources without starting sound. |
| `Ringing` + Snooze | Stage a fresh token, register the exact wake-up and commit `Snoozed` before silencing. If arming fails, keep ringing and display the failure with Dismiss available. A snooze crossing the next repeat coalesces with that repeat. |
| Live attempt + Dismiss | Mark that occurrence `Dismissed`, cancel its snooze, silence it and keep the next repeat. Disable a finished one-shot. A stale Dismiss cannot stop a later attempt. |
| Deadline, permanent output failure or rejected service | Mark `Missed` or `Failed` with reason. Show a missed-alarm notice when allowed. Preserve future occurrences. |
| Two alarms overlap | Keep independent records sorted by due time and ID. One service owns a single player and vibrator. Show separate controls and deadlines. On owner termination promote the next live alarm without resetting its timeout. |
| Service process dies | Reconcile redelivered start tokens against durable live state and the original deadline. Resume only unexpired, unacknowledged work. Honor user stop. Never replay terminal states or extend a timeout. |

Every terminal transition stops owned audio and vibration, abandons focus, releases wake locks, removes obsolete notifications, closes stale screens and stops the foreground service when the last occurrence ends. Bound wake locks by the remaining ring duration. Use monotonic deadlines within a boot, wall estimates only across boot. Keep an independent timeout even if no UI appears.

## Schedule a notification reminder

Use [AlarmManager](https://developer.android.com/develop/background-work/services/alarms/schedule) for ordinary timed notifications. Reminders never start the ringing service, claim Android's next-alarm slot or use a full-screen intent.

```rust
use hobel::alarms::{self, Alarm, Timing, When};

let review = Alarm::new("review", When::daily_local(8, 30), "Review notes")
    .timing(Timing::ExactWhileIdle)
    .sound(true);
alarms::schedule(review, |result| eprintln!("{result:?}"));
```

`schedule` returns the ID, resolved next fire time and applied timing. `cancel(id)` is idempotent. Removing a posted reminder is separate. Bound the combined store to 128 active definitions and 8 KiB per record, with a separate last 32 terminal outcomes. These are proposed Hobel limits. Surface OS limits independently.

| Timing | Android operation | Meaning |
|---|---|---|
| `Flexible` (default) | `set` | May wait through idle. |
| `WhileIdle` | `setAndAllowWhileIdle` | Inexact, eligible during idle. |
| `Exact` | `setExact` | Tight timing while awake; Doze may delay. |
| `ExactWhileIdle` | `setExactAndAllowWhileIdle` | Time-critical user event; still subject to [idle quotas](https://developer.android.com/training/monitoring-device-state/doze-standby). |

Use wakeup types to wake the CPU, never to unlock the screen. `When::at` takes a future Unix millisecond instant (`RTC_WAKEUP`). `When::after` takes a positive duration (`ELAPSED_REALTIME_WAKEUP`); retain a wall-time estimate for reboot recovery only. Record the boot generation with the elapsed deadline. Preserve the elapsed deadline across manual time changes within one boot. Reject invalid dates, times, overflows, empty IDs and past one-shots.

`daily_local` and `weekly_local` follow the device zone and schedule successive RTC one-shots. Repeating Android alarms are inexact. Compute from the intended civil date, never add 24 hours or count from receipt. In a gap, shift by its duration; in an overlap choose the first offset and fire once per civil occurrence. Persist the last consumed occurrence. Recompute future dates after clock or zone changes. [Java time](https://developer.android.com/reference/java/time/LocalDateTime#atZone(java.time.ZoneId)) is available at the Android floor.

| Europe/Zurich input | Observed Kotlin/JVM result |
|---|---|
| 2027-03-28 02:30 | 03:30 UTC+02:00 |
| 2027-10-31 02:30 | 02:30 UTC+02:00, first occurrence |

### Access and delivery

1. Ask separately for [notification permission](https://developer.android.com/develop/ui/views/notifications/notification-permission) via `hobel_notify` on API 33+. Check app and channel status before scheduling and at delivery. Explain blocked notifications. Sound respects channel settings and Do Not Disturb.
2. `exact_access` checks declaration and `canScheduleExactAlarms()` on API 31+. Treat missing configuration, denied access and unsupported host separately. Explain why, then call `open_exact_settings` from a gesture. Recheck on return. Never turn `Exact` into `Flexible` without a new user choice. Do not add the restricted `USE_EXACT_ALARM` permission by default.
3. Serialize operations per app on a worker. Keep versioned records in credential-protected no-backup storage. Model `PendingArm`, `Armed`, `Blocked`, `Consumed` and cancellation explicitly. Give each replacement and occurrence a fresh token in the data URI of an immutable pending broadcast to a private receiver. Match ID, generation and occurrence before acting. Never store user text in the intent URI.
4. Validate before replacing. Stage the candidate while keeping the previous row, register it, then durably promote it and cancel the old token. On failure discard and cancel the candidate. Recover uncommitted candidates by rolling them back; re-arm the committed future request. Persist cancellation before calling Android so old broadcasts are harmless. Report storage and platform failures without pretending a transaction spans both.
5. On matching delivery, durably consume the occurrence and stage the next one before posting. Reject duplicate and stale broadcasts. Arm the next even when the channel became blocked. Use a context-only posting function shared with `HobelNotify` and a stable reserved notification tag per alarm. Keep the normal `on_click` path and include the opaque alarm ID. Record posted, blocked, failed or interrupted. An interrupted post may be missed; never promise exactly-once sound across a crash.
6. Reconcile on first foreground after startup, `BOOT_COMPLETED`, `MY_PACKAGE_REPLACED`, time/zone change and exact-access grant. Check current access again. Revocation can stop the process and cancel exact alarms. Keep affected requests blocked until granted or canceled. Normal delayed system delivery still posts once. Recovery after loss skips missed calendar occurrences and marks expired one-shots missed; do not replay a backlog. Distinguish a pending delayed broadcast from recovery by cause; foreground refresh alone must not discard overdue armed work.

Keep receiver work below the [broadcast deadline](https://developer.android.com/develop/background-work/background-tasks/broadcasts). A wakeup covers `onReceive`, not arbitrary later work. For asynchronous alarm delivery acquire a short, timeout-bounded partial wake lock before returning and release in `finally`; add `WAKE_LOCK` only to the alarm capability. Chunk recovery through a private one-off `JobScheduler` job if necessary, separate from app periodic jobs. No background activity launch or arbitrary Rust callback at fire time.

**Boundaries:** Android [force-stop](https://developer.android.com/about/versions/15/behavior-changes-all) differs from process death. Android 15 cancels pending intents and disables widgets until the user reactivates the app. No app can promise delivery while powered off, force-stopped or denied scheduling access. Reconcile after reactivation. Ordinary reminders resume after unlock; wake-up alarms use Direct Boot.

## Decisions for implementation

| Choice | Recommendation | Cost of the alternative |
|---|---|---|
| General widget renderer or native cards | Native cards with per-instance data and links. | A larger Rust layout language offers more combinations but must reject unsupported Android controls and prove accessibility per combination. |
| Ringing architecture | App-owned service and native lock-screen controls, with a Rust editor. | A window-only controller would require the normal app to initialize before unlock. Notification sound alone cannot manage snooze, looping or overlapping alarms. |
| Preserve a warm task or launch directly from static XML | Use the isolated static entry activity. | Direct XML is simpler but can discard the running task. |

The clock is complete only when a physical device rings under the app's identity after a locked reboot and the user can snooze and dismiss it without unlocking. A system clock application must not participate in this test.
