---
document:
  type: "design"
  id: "DESIGN-0001"
  title: "Android home screen and alarms in Hobel"
  description: "How Rust apps publish launcher shortcuts, update home widgets and schedule reminders without a running window."
  status: "draft"
  revision: 1
  created_at: "2026-12-12T20:39:27+01:00"
  updated_at: "2026-12-12T20:39:27+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Choose Android integrations that work outside Hobel's frame loop"
      changes: ["Compare platform options and define proposed APIs, examples, lifecycle and failure behavior"]
---

# Android home screen and alarms in Hobel

Let a Rust app offer **New session**, reopen recent sessions from the launcher, show a resizable session card and remind the user at a chosen time. Android owns these surfaces while the app is closed. Hobel supplies the data and routes taps back to the app.

This is a proposal. The examples below are drafts for app authors, not available APIs. They use fictional gallery data. Android controls menu size, ordering within its ranking rules, pin confirmation and notification presentation.

## What the user sees

| Gesture | Expected result | If the target is gone |
|---|---|---|
| Hold the app icon, tap **New session** | Open a blank composer. Leave the previous draft intact. | Always available on a supporting launcher, even before first app launch. |
| Tap **Orchard**, a recent or pinned session | Open that session after checking the current account. | Show the session list with “Session unavailable”. Disable stale pins. |
| Add **Recent sessions** from Widgets | Show a title and action. A larger card adds recent rows. Each row opens its session. | Show a localizable empty state with **Open app**. |
| Schedule **Review notes** | Android posts a reminder even after normal process death. Tapping it opens the matching reminder. | Explain denied access or a blocked channel. Never claim a notification was seen. |
| Set a wake-up alarm in Clock | Open the device's Clock app with the time filled in. | Explain that no clock app handled the request. |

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
alarm -> private receiver -> notification -> user tap -> hobel_notify::on_click
resize / restore -> provider -> saved snapshot -> RemoteViews -> launcher
```

Use `hobel::app_shortcuts`, `hobel::home_widgets` and `hobel::alarms`. Follow `background` with public, host-testable Rust models and typed `Unsupported` on other targets and headless hosts. Keep the platform bindings under `platform/android/bridge`. No new fields on app specs, no changes to keyboard shortcuts or runtime clocks.

Use builders and non-exhaustive result enums. Mutations that touch storage or Binder take an owned request and a `FnOnce(Result<T, Error>) + Send + 'static` reply. Queue bounded work off the UI thread. Complete once, including `Busy`, `Unsupported`, invalid input, missing component, denied access or platform failure. Release locks before invoking callbacks. A UI caller posts results through its `AppHandle`.

Each feature owns its queue and request tickets. Use `enum State`, `step` and effects for pending UI requests, supersession and stale results. Keep only application context for ongoing work. Check the resumed activity on the main thread for settings, Clock and pin prompts. No automatic prompts, timer retries or polling. Cold Android callbacks use bounded local work, `goAsync()` when needed and `finish()` in `finally`, including queue rejection. Never wait for the app or network.

### Build once, opt in per app

Proposed `Hobel.toml` for the gallery. Labels and icons are normal app resources. The first scheme matches the existing gallery filter.

```toml
[app]
id = "dev.hobel.gallery"
name = "Hobel Gallery"
schemes = ["hobel-gallery"]

[app.capabilities]
alarms = true
exact_alarms = true
clock_handoff = true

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

Default to no entries and all capabilities off. `alarms` adds the alarm and recovery receivers, a recovery job service, `POST_NOTIFICATIONS`, `WAKE_LOCK` and `RECEIVE_BOOT_COMPLETED`. `exact_alarms` requires `alarms` and adds only `SCHEDULE_EXACT_ALARM`. `clock_handoff` independently adds `com.android.alarm.permission.SET_ALARM`. A dynamic-only app needs a routable launcher, no alarm or widget declarations.

Pass each validated table as a JSON object through repeatable driver arguments `--app-shortcut` and `--home-widget`. Supply booleans with `--alarms`, `--exact-alarms`, `--clock-handoff`. The driver validates direct invocations too. This keeps one user config and the script's Python 3.10 support. Generate in staging only. Never interpolate labels or URLs into Kotlin source.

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

## Schedule a reminder or set a wake-up alarm

Use [AlarmManager](https://developer.android.com/develop/background-work/services/alarms/schedule) for app-owned reminders and a separate [Clock intent](https://developer.android.com/guide/components/intents-common#Clock) for a wake-up alarm. A delivered notification is not a ringing alarm clock. Clock owns ringing, snooze and dismissal. A successful handoff means Clock opened, not that an alarm was saved. The app cannot cancel a handed-off alarm by its Hobel ID.

```rust
use hobel::alarms::{self, Alarm, Timing, When};

let review = Alarm::new("review", When::daily_local(8, 30), "Review notes")
    .timing(Timing::ExactWhileIdle)
    .sound(true);
alarms::schedule(review, |result| eprintln!("{result:?}"));
```

```rust
use hobel::alarms;

alarms::open_clock(7, 15, "Wake up", |result| eprintln!("{result:?}"));
```

Use `AlarmClock.ACTION_SET_ALARM` with hour, minute and message, keep confirmation UI, handle missing activity. For owned alarms, `schedule` returns the ID, resolved next fire time and applied timing. `list` returns persisted state and last delivery outcome. `cancel(id)` is idempotent and stops future delivery; notification removal is separate. Bound the store to 128 active requests and 8 KiB per record, with a separate last 32 terminal outcomes. These are proposed Hobel limits. Surface OS limits independently.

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

**Boundaries:** Android [force-stop](https://developer.android.com/about/versions/15/behavior-changes-all) differs from process death. Android 15 cancels pending intents and disables widgets until the user reactivates the app. After reboot, app-owned schedules resume after unlock. [Direct Boot](https://developer.android.com/privacy-and-security/direct-boot) would require storing a separate minimal schedule before unlock. Keep private reminder data protected; use Clock for wake-up alarms. No automatic full-screen UI, continuous ringing service or permission to bypass Do Not Disturb.

## Decisions for implementation

| Choice | Recommendation | Cost of the alternative |
|---|---|---|
| General widget renderer or native cards | Native cards with per-instance data and links. | A larger Rust layout language offers more combinations but must reject unsupported Android controls and prove accessibility per combination. |
| Full alarm clock or reminders plus Clock | Ship scheduled notifications and explicit Clock handoff. | Owning ringing, snooze and pre-unlock reliability requires a separate UX, storage and audio policy. |
| Preserve a warm task or launch directly from static XML | Use the isolated static entry activity. | Direct XML is simpler but can discard the running task. |

The scope decision that matters most is whether a product must **ring under its own name before first unlock**. If yes, design a dedicated alarm-clock mode with explicit privacy and dismissal rules before promising that behavior. The proposed default delegates it to Clock.
