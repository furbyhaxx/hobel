---
document:
  type: "plan"
  id: "PLAN-0016"
  title: "Implement Android launcher shortcuts, home widgets and an independent alarm clock"
  description: "Build and verify app-owned alarms through locked reboot, launcher integrations, examples and distribution."
  status: "draft"
  revision: 4
  created_at: "2026-12-12T20:42:49+01:00"
  updated_at: "2026-12-13T16:58:40+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 4
      reason: "Record implementation, emulator verification and remaining device-matrix gaps"
      changes: ["Update progress with observed test, build and API 37 emulator results; list unavailable physical-device and older-API checks"]
---

# Implement Android launcher shortcuts, home widgets and alarms

Build the [proposed Android APIs](../../designs/0001-android-home-and-alarms.md) in the gallery and a standalone `examples/android-alarm-clock` app. An app author should be able to ship all three using Rust, app resources and `Hobel.toml`, without writing Kotlin or adopting Gradle. The AAR must offer the same behavior to custom hosts.

- **Done:** CLI/packager support, shared JNI transport (`HobelRequests`), `hobel::app_shortcuts`, `hobel::home_widgets`, `hobel::alarms`, Direct Boot alarm engine/service/lock-screen activity, context-only reminder posting, `examples/android-gallery` home/alarm panels, `examples/android-alarm-clock`, docs (`ANDROID.md`, `IOS.md`, `WEB.md`, `crates/hobel-notify/README.md`, changelog), host unit/JVM tests, release APK/AAB/universal APK and minified AAR consumer builds, and API 37 phone emulator checks (targetSdk 35 and 37).
- **Now:** run the remaining physical-device acceptance (audible ringing, physical haptics, file-encrypted locked reboot, second launcher) and older Android API matrix (API 26–34).
- **Next:** close and delete `PLAN-0016` once the physical-device and older-API matrix passes.

## Integration contracts

Use the design's names and resource/manifest conventions. All worktrees start from the same revision. Integration owns root Cargo files, lib.rs, Android shared bridge, activity lifecycle, Gradle test dependencies (JUnit 4.13.2 and org.json JVM), HobelNotify, gallery hub and alarm scene, alarm Rust module, docs and changelog. Each slice writes its own files only. Resources from `crates/hobel/android/src/main/res` have filenames prefixed `hobel_widget_` or `hobel_alarm_`, including keep files. Python stages only the opted-in prefixes. Kotlin never uses generated R. Additional Kotlin provider class per widget: `package dev.hobel; class HobelWidget_sessions : HobelWidgetProvider()`; provider metadata `dev.hobel.widget.empty` is a string resource via android:resource and `dev.hobel.widget.url` via android:value. Use receiver label, derive ID from class, include locale change action. Alarm receiver and boot receiver as named in design for both alarms and clocks, other components clock only. Application metadata `dev.hobel.alarms`, `dev.hobel.exact_alarms`, `dev.hobel.alarm_clock`, `dev.hobel.full_screen_alarms` boolean true for each selected flag. CLI emits flags exactly as designed, Python helper files if any belong to packaging slice including wiring `crates/hobel-cli/src/android.rs`.

### Shared JNI transport (integration owner)

`crate::android_request::send(feature: &str, request: serde_json::Value, reply: impl FnOnce(Result<serde_json::Value, String>) + Send + 'static)` available on all targets; feature is `shortcuts`, `widgets` or `alarms`. Transport Err string codes `Unsupported`, `Busy`, `Superseded`, `Failed`. Request and response are JSON objects; each feature chooses its own payload with `op` request key and `error` response string code if failed (otherwise no error field). Kotlin objects `dev.hobel.HobelAppShortcuts`, `dev.hobel.HobelHomeWidgets`, `dev.hobel.alarms.HobelAlarms` implement `fun request(context: Context, activity: Activity?, request: JSONObject): JSONObject` called by my `dev.hobel.HobelRequests` on a separate bounded serial worker per feature. I provide `HobelRequests.enqueue(feature: String, task: () -> Unit): Boolean` for receivers/lifecycle to use the same worker. I coalesce queued shortcuts publish calls and return Superseded; shortcuts object provides `fun resume(context: Context)` for throttle retry, alarms object provides `fun resume(context: Context)` reconciliation, both on worker. I provide `HobelRequests.foreground(activity: Activity?, block: (Activity) -> JSONObject): JSONObject` for user prompts on main, blocks worker with timeout. Callbacks in Rust use owned results. Integration handles opt-out host wiring. No duplicate JNI.

### Rust API for gallery and clock

All operations take a final callback `impl FnOnce(Result<T, Error>) + Send + 'static` and return (). All feature errors implement Display, Debug. Shortcuts `publish(Vec<Action>) -> Publication` with `published, omitted: Vec<String>`, `pinned() -> Vec<String>`, `update(Action)`, `report_used(&str)`, `enable(&str)`, `disable(&str)` each -> (), `request_pin(&str)` -> Requested success (Debug). Widget `publish(&str, Card)`, `publish_instance(&str, i32, Card)`, `clear(&str)`, `clear_instance(&str,i32)` -> (), `instances(&str) -> Vec<Instance>` with `id: i32, width: i32, height: i32`, `request_pin(&str)` -> Requested (Debug). Gallery home slice provides `home::app` if needed but integrate into `hub::Hub` via `home::Home: Default`, `home::route(s: &mut crate::hub::Hub, url: &str, tx: &mut hobel::Tx) -> bool`, `home::view(s: &crate::hub::Hub, cx: &mut hobel::Cx<crate::hub::Hub>) -> hobel::El`, `home::ready(s: &mut crate::hub::Hub, tx: &mut hobel::Tx)`, `s.home: home::Home` in hub. Display view as inline section within hub's scroll. Use its AppHandle pattern; report any further wiring. I add gallery Hobel.toml per design plus second widget kind `favorites` and gallery resources.

Clock API `hobel::alarms` provides `When::{at(i64), after(Duration), daily_local(u8,u8), weekly_local(u8,u8,u8), once_local(u8,u8)}` (weekday mask Monday bit 0). `Tone::{System, Silent, Bundled(String)}`. `AlarmClock::new(id: impl Into<String>, when: When, label: impl Into<String>)` with design builders. `arm(AlarmClock)`, `set_enabled(&str,bool)` -> Entry, `list()` -> `Vec<Entry>`, `cancel(&str)`, `snooze(&str)`, `dismiss(&str)`, `preview(Tone)`, `stop_preview()`, `open_exact_settings()`, `open_full_screen_settings()` -> (), `exact_access()`, `full_screen_access()` -> bool, `next(When)` -> String (localized). `Entry` public fields `id, label, next, state, outcome, warning: String`, `enabled, clock, vibrate: bool`, `hour, minute, days: u8`, `snooze_minutes, ring_minutes: u16`, `tone: Tone`, `occurrence: Option<String>` (active ring token). Types Clone+Debug. Use `hobel_notify` for notification permission. Bundled tone name `hobel_alarm_bell`. `showIntent` opens launcher VIEW `hobel-alarm://show/<opaque>`; editor refresh list and show details by `Entry.key: String` opaque. Standalone Cargo package `android-alarm-clock`.

### Alarm wire and ringing interface

`HobelAlarms.request` ops `arm`, `schedule` (reminder), `list`, `set_enabled`, `cancel`, `snooze`, `dismiss`, `preview`, `stop_preview`, `open_exact_settings`, `open_full_screen_settings`, `exact_access`, `full_screen_access`, `next`. Flat request fields: `id, label, body, timing, tone, occurrence, when: String`, `hour, minute, days, millis, snooze_minutes, ring_minutes: number`, `sound, vibrate, enabled: boolean` as relevant. when is `at|after|once|daily|weekly`, tone is `system|silent|<raw name>`, timing `Flexible|WhileIdle|Exact|ExactWhileIdle`. Entry JSON matches Rust fields above with occurrence omitted if inactive, strings default empty, label never in device store. Replies `{entry:...}` for arm/schedule/set_enabled, `{entries:[...]}` list, `{allowed:bool}` access, `{next:string}` next, `{}` for unit, `{error:code, message:detail}` failure with `ExactAccessRequired`, `NotificationsBlocked`, `Unsupported`, `Invalid`, `Missing`, `Busy`, `Stale`, `Failed`. I provide Kotlin `dev.hobel.HobelNotify.postReminder(context: Context, id: String, title: String, body: String, sound: Boolean): Boolean` and `HobelNotify.allowed(context: Context, sound: Boolean): Boolean`.

Alarm engine owns `HobelAlarms`, `HobelAlarmBootReceiver`, `HobelAlarmReceiver`, `HobelAlarmControlReceiver` and `internal data class Ring(val token:String, val due:Long, val deadline:Long, val tone:String, val vibrate:Boolean, val snoozeMinutes:Int)` in `dev.hobel.alarms`; due wall ms, deadline elapsed realtime ms. It supplies `HobelAlarms.active(context:Context): List<Ring>` sorted including Starting; `HobelAlarms.event(context:Context, token:String, event:String): Boolean` events `ready`, `missed`, `failed`, `snooze`, `dismiss`, `audio_failed`, `fallback`, `focus_lost`, `playing`. Both called only on shared alarms worker. `event` returns false for failed/stale. Engine validates service redelivery by token and deadline, starts service via `context.startForegroundService(Intent(context,HobelAlarmService::class.java).putExtra("token", token))` after claim. On any live change including cancel, snooze, dismiss and timeout engine calls `HobelAlarmService.changed(context)` (refresh already-running service and activity; never start new service for this). Immutable control receiver intents use `action="snooze"` or `"dismiss"`, `data=Uri.fromParts("hobel-alarm-control",token,null)`. On failed snooze keep live and notify user. Ringing slice supplies `HobelAlarmService`, `HobelAlarmActivity`, static Kotlin companion methods `HobelAlarmService.changed(context:Context)`, `HobelAlarmService.allowed(context:Context):Boolean` (check channel and notifications), `HobelAlarmService.preview(context:Context,tone:String):Boolean`, `HobelAlarmService.stopPreview()` callable on any thread. I call stopPreview on pause. Ringing slice delivers missed/failed notifications via `HobelAlarmService.missed(context:Context, token:String)` called by engine. Service uses `dev.hobel.HobelRequests.enqueue("alarms") { ... }` for engine ops. Shared serial worker must not wait for itself.

## Starting points and boundaries

| Area | Read first | Keep working |
|---|---|---|
| Packaging | `crates/hobel-cli/src/config/{mod,parse}.rs`, `build_cmd.rs`, `android.rs`, `scripts/android_app.py` | The CLI embeds the script. Both `run` and `build` use `build_android_packager_args`. The script discovers the pinned dependency's Kotlin sources. Generated and custom manifests, APK and AAB must agree. |
| Launch | `crates/hobel/android/src/main/java/dev/hobel/HobelActivity.kt`, `crates/hobel/src/platform/android/links.rs`, `crates/hobel/src/open_url/incoming.rs` | `ACTION_VIEW` already queues until a listener exists. `onCreate` currently forwards even on recreation. Preserve auth, shares and notification handling. |
| Native calls | `crates/hobel/src/platform/android/{host/jni.rs,bridge/jobs.rs,permissions.rs}`, `HobelView.kt`, `HobelJobService.kt` | Reuse JNI registration, guarded callbacks and request tickets. Jobs may start without a window. Keep minSdk 26 and no AndroidX dependency. |
| Notifications | `crates/hobel-notify/src/{android,android_payload}.rs`, `HobelNotify.kt` | Today posting requires an attached host. Preserve body/action identity, click info filtering, permission checks, channel settings and silent default. |
| Example | `examples/android-gallery/{AndroidManifest.xml,src/lib.rs,src/hub.rs,src/notify_scene.rs,src/platform_apis.rs}` | Use the existing `hobel-gallery` scheme, `singleTask` activity, hub URL hook, notification listener and job handler. Leave the minimal `android-hello` sample opted out. |

Paths named `Hobel*.kt` below are under `crates/hobel/android/src/main/java/dev/hobel/`. Rust feature modules live in `crates/hobel/src/`, JNI modules under `platform/android/bridge/`. Keep examples and tests with the change that makes them work. Do not publish docs for unimplemented methods.

## 1. Launch a static action without losing the running session

**One integration owner** handles the CLI, packager, JNI registration lists, shared activity hooks, gallery hub and manifest. Each subsequent feature owns its Rust module, Kotlin classes, scene and sibling tests. Keep shared-file edits with the integration owner. When extracting Python helpers, embed them in the installed CLI too; it cannot import a checkout at runtime.

1. Extend `AndroidBuildConfig` and the strict TOML parser with `[[build.android.shortcuts]]`: `id`, `label`, `icon`, `url`. Preserve order through config resolution. Add `--app-shortcut` per object to `build_android_packager_args` with JSON encoding. Parse it in the Python driver. Reject unknown fields, duplicate IDs, a route outside the configured scheme, invalid resource references and conflicting launcher metadata with the offending field and path. No shortcut means no derived entries.
2. Use the final app ID after `manifest_for` resolves overrides. Merge matching `VIEW` filters and metadata once. Stage `res/xml/hobel_shortcuts.xml` with resource labels and explicit target package/class. Use XML serialization. Add `android.app.shortcuts` to the `MAIN/LAUNCHER` activity. Add the opt-in no-display `HobelShortcutActivity` with empty task affinity. Use activity metadata keyed by `hobel.static.<id>` to look up the URL by intent action. Accept only declared IDs in that namespace and forward only the packaged route. No arbitrary delegation.
3. Use `NEW_TASK | CLEAR_TOP | SINGLE_TOP` for the fresh launcher intent. Finish the forwarding activity on all paths. Check warm reuse, Back and task history. Track whether the current `VIEW` was consumed in `HobelActivity` instance state. Forward fresh intents including successive identical URLs. Preserve `onNewIntent`, `setIntent`, notification and share consumption and OAuth priority.
4. Add the gallery's `Hobel.toml`, string and icon resources, and `src/home/` demo. The hub routes validated URLs to a composer, list or authorized session. Keep the active draft when opening another composer. Show a visible destination and event count. Never create a session record just because a link was opened. Do not echo private URLs to logs. Keep the existing unrelated gallery link demo working.
5. Include direct-script instructions in the gallery docs. The script takes flags; it does not read `Hobel.toml`. A custom AAR example must show the launcher metadata, forwarding activity, shortcut XML with the actual package ID and `VIEW` handling. Update `crates/hobel-cli/README.md`, the config template guidance in `src/new.rs` and relevant help, without enabling any sample feature in new apps.

**Regression tests:** extend `crates/hobel-cli/src/config_tests.rs` and the Android argument tests, and `CapabilityManifestTests` in `scripts/test_android_app.py`. Parse emitted XML and inspect the linked APK. Exercise two application IDs, Unicode labels, XML escaping, duplicate and conflicting metadata, unknown keys, unsupported older Kotlin hosts and builds with no options. Test the embedded CLI from outside the checkout. In `android-gallery`, test malformed IDs, encoded slash, login change, missing target and a valid route arriving before the first frame.

**Exit:** install without launching. Long-press the icon and open **New session**. Type a draft, go Home and invoke it again. The previous draft remains accessible, the count advances once per tap and Back never exposes a blank activity. Recreate the activity without another tap and check that the count does not advance. A deep-link shell command alone cannot prove this.

## 2. Publish, reorder and pin recent sessions

1. Add `pub mod app_shortcuts` in `lib.rs`, `app_shortcuts.rs`, `app_shortcuts/tests.rs`, `bridge/app_shortcuts.rs` and `HobelAppShortcuts.kt`. Keep the keyboard `shortcuts` module private and unchanged. Bind the application context when the view or job starts. Register only the feature's native completions in `host/jni.rs`. Cache class and method references, attach each calling thread and bound each local JNI frame.
2. Implement `Action::new`, label/icon builders, `publish`, `update`, `disable`, `enable`, `request_pin`, `pinned` and `report_used`. One bounded request queue per feature. Every accepted request gets one result. Use an opaque ID, title, explicit `VIEW` URI and rank. Never use a title as an ID. Handle locked users, invalid IDs, immutable conflicts, unsupported launcher, busy foreground prompts, partial writes and throttling separately.
3. Compute capacity for the selected activity from the manager limit minus static and foreign dynamic entries. Keep the ordered prefix. Compare only owned IDs and content. Remove obsolete dynamic entries, then upsert changes. Refresh mutable pinned-only entries separately. Never remove foreign shortcuts. Return actual published and omitted IDs. Keep only the latest pending list on throttling; retry on foreground or explicit refresh. Do not poll.
4. Add **Publish recents**, **Pin**, **Rename**, **Delete**, **Sign out** and **Refresh** to the gallery. Use Orchard, Field notes and Sketches. Show the actual manager result separately from what the launcher displays. Reorder on a successful open. Ordinary eviction preserves pins; deletion and sign-out disable them. Restore authorized entries and refresh icons/labels after restore or locale change. Prompt only on a foreground tap. Show `Requested` until a pin is confirmed.

**Regression vectors:**

| Input or event | Assert |
|---|---|
| Capacity 4, one static, one foreign dynamic, three requested | First two accepted, third reported omitted. Foreign entry and its icon survive. |
| Capacity exhausted or empty list | Remove only owned recents. No new entries. |
| Same ID twice, missing icon resource or invalid route | Reject before mutating Android state. |
| Publish A, B, C while throttled between removal and add | Report partial state, resolve superseded work once, publish only C on resume. |
| Pinned A leaves recents, changes title, then is deleted | Pin opens A, updates without rejoining recents, then becomes disabled. |
| Pin refused, unsupported, accepted, or user dismisses | Never report a pin based on the request boolean. No hung reply. |
| Restore, locale change, sign-out during a queued publish | Only current, authorized, localized entries return. Old links cannot reopen private data. |

**Exit:** long-press a supporting launcher, open two different sessions cold and warm, pin one, evict it, then delete it. Record both the publisher's list and visible menu. Do not assert a universal four-row menu.

## 3. Home widgets

After the packaging contract in step 1, this work is independent of dynamic shortcuts. The integration owner adds `[[build.android.widgets]]` (`id`, `label`, `empty`, `url`), repeatable `--home-widget`, resource staging and generated provider classes. Use stable `dev.hobel.HobelWidget_<id>` names derived only from validated IDs. Reordering config must not strand an installed widget.

- Add `home_widgets.rs`, `bridge/home_widgets.rs`, `HobelHomeWidgets.kt`, a shared `AppWidgetProvider` base and layouts under `crates/hobel/android/src/main/res`. Use the same templates for the AAR and script. Keep resources through shrinking. Generate provider metadata, initial layout, preview and resize constraints. Support two kinds and multiple instances per kind. Confirm the widget picker works before first Rust launch.
- Implement `Card::new`, `row`, `publish`, `instances`, `publish_instance`, `clear_instance`, `clear` and `request_pin`. Validate the three-row and 16 KiB limits before JNI. Keep a default and per-live-instance overrides in a bounded, atomic, versioned store. Serialize add, update, resize, restore, delete, locale and sign-out events. Match provider and live ID before applying. Handle paired restore IDs and lost snapshots. Remove obsolete tap tokens.
- Use full `RemoteViews` updates with immutable per-slot activity intents, compact and expanded templates, API 31+ responsive maps and pre-31 options. Render a safe initial state after corrupt or absent data. Keep 48 dp targets, native text scaling, night colors, RTL and TalkBack order. Attach job context so a background sync can update content without a view. Avoid startup or recurring refresh for a static card.
- Add **Widgets** to the example: preview, request placement, list instances, choose different content per ID, clear one and clear all. Demonstrate independent taps and the empty state. Link to the actual picker for manual placement instructions if pinning is unavailable.

**Prove:** test serialization boundaries, stale revisions, duplicate restore delivery, removed and reused IDs, shrinking from three rows to zero, cold job publication, sign-out racing resize and missing resources. On a launcher add two copies, resize just one across both layout thresholds, change language/theme/font scale, kill the process, tap each row, restore and remove one. The other copy keeps its settings. No stale row opens, no new Hobel window appears on resize and no old content returns after sign-out.

## 4. Independent alarm clock

The clock owns its schedule, sound, vibration, notification, lock-screen activity, snooze and dismissal. No `ACTION_SET_ALARM`, `SET_ALARM` permission or dependency on an installed Clock app. A notification, recorded callback or successful API call alone fails the ringing test.

### 4A. Package and arm a real wake-up

1. Add independent `alarm_clock` and `full_screen_alarms` options under `[app.capabilities]` and driver flags `--alarm-clock` and `--full-screen-alarms`. Require the clock for full-screen use. The clock alone includes exact access. Opt the dedicated example into both. Keep ordinary apps free of all clock permissions and components. Test CLI, direct script, AAR, release shrinking, APK and AAB. Check for incompatible app-provided declarations instead of silently replacing them.
2. Package `SCHEDULE_EXACT_ALARM`, `POST_NOTIFICATIONS`, `RECEIVE_BOOT_COMPLETED`, `WAKE_LOCK`, `VIBRATE`, `FOREGROUND_SERVICE` and `FOREGROUND_SERVICE_SYSTEM_EXEMPTED`. Add `USE_FULL_SCREEN_INTENT` only for explicit opt-in. Register private, direct-boot-aware `HobelAlarmBootReceiver`, `HobelAlarmReceiver`, `HobelAlarmControlReceiver`, `HobelAlarmService` (`systemExempted`) and `HobelAlarmActivity`. Include a licensed, offline `res/raw` bell, small icon and localized controls. Keep resource names through shrinking. Verify locked startup never touches the normal app's credentials.
3. Add `alarms.rs`, `alarms/` and `bridge/alarms.rs`. Expose `AlarmClock::new`, `When::{at,after,daily_local,weekly_local}`, `Tone`, `arm`, `list`, `set_enabled`, `cancel`, `snooze`, `dismiss`, `exact_access`, `open_exact_settings`, `full_screen_access` and `open_full_screen_settings`. Use typed results with opaque occurrence tokens. Validate nonempty weekdays, positive duration, output availability and bounded snooze/ring settings. `arm` must fail visibly when exact scheduling is denied. No fallback to a reminder.
4. In `dev/hobel/alarms/` keep a Kotlin scheduler, reducer, storage and effects separate from UI. Key durable records by random ID, revision, civil occurrence and attempt. Serialize mutations. Store the minimal schedule and active ring state in device-protected no-backup storage. Store labels and private mappings separately, keyed by revision. Stage replacement, call `AlarmManager.setAlarmClock`, promote on success, retire the old token. Roll back on failure. Ignore stale operations after edit, disable or deletion.
5. Use separate immutable explicit pending intents for firing, read-only next-alarm details and control buttons. `LOCKED_BOOT_COMPLETED` restores clocks without credential access; `BOOT_COMPLETED` joins private details idempotently. Handle update, time and zone changes, foreground reconciliation and exact-access grants. Re-arm future clocks and recover once within the five-minute missed window. Do not start the service at boot. Persist missed outcomes outside the window. Bound receiver work and prioritize the earliest deadline.

### 4B. Ring and stop without Rust or a window

1. On a valid wake-up the receiver claims `Starting` and starts `HobelAlarmService` under the exact-alarm exemption. Bound its transition wake lock. Promote immediately, before audio focus or I/O. Use the eligible foreground type on API 34+ and guard newer APIs. Handle service denial, promotion failure and stale intents explicitly. No use of `HobelMediaService`, application entry, job callback, foreground activity launch or network.
2. Own one looping local player and vibrator. Request transient focus and `USAGE_ALARM` on both focus and playback. Use alarm vibration attributes, bundle a Direct Boot fallback for inaccessible tones, respect vibration-only, volume, audio policy and focus changes. Bound the wake lock and stop deadline using elapsed time. Clean up on every terminal path, including cancellation before player preparation completes.
3. Build a separate high-importance alarm channel and immediate foreground notification with Snooze and Dismiss actions. Use notification full-screen presentation only when allowed, otherwise keep notification controls. Implement the native lock-screen activity with large labeled buttons, generic locked content, localized time, large fonts, RTL and TalkBack. Keep the keyguard intact. Back or rotation must neither stop nor restart audio. The main app opening during a ring must show controls first.
4. Persist `Starting`, `Ringing`, `Snoozed`, `Dismissed`, `Missed` and `Failed` transitions in one reducer. `snooze` must successfully schedule a new exact token before stopping the player. `dismiss` stops one occurrence. `cancel` invalidates the entire definition. Schedule the next recurring civil date independently. Preserve all simultaneous occurrences with one output owner, ordered by due time then ID. Promote the next on dismissal. Reconcile redelivery after a service crash against the original deadline. Respect explicit user stop.

### 4C. Ship a usable example and keep reminders distinct

- Register `examples/android-alarm-clock` in the workspace, following `examples/android-gallery`'s Android library entry. Give it a distinct package, icon and alarm editor. Build a list with enable switches, add/edit/delete, one-shot time, selected weekdays, label, tone preview, vibration-only, snooze length, auto-silence and next occurrence. Include permission status, missed alarms, active controls and a **Ring in one minute** path that uses the production scheduler. No debug trigger or external Clock intent.
- Exercise the same clock API from the gallery alongside the home integrations. Show limited full-screen access independently of exact access. Keep `alarms` and `exact_alarms` as separate opt-ins for the **Reminders** scene. Implement `Alarm::new`, the four reminder timing modes, body/sound, `schedule`, replacement and cancellation using the shared calendar math and token checks. Keep reminder content credential-protected until unlock.
- Split context-only reminder posting from `HobelNotify.kt`. Preserve tag, click, reserved-key and channel conventions in `crates/hobel-notify/src/android_payload.rs`. Keep reminder taps in `notify_scene`. Use bounded receiver work and finish `goAsync` on every path. If long recovery needs a job, use a private `BIND_JOB_SERVICE` service and isolate its ID from existing periodic app jobs. Never depend on a deferred job to ring a clock.

**Prove with injected clocks and fault points in the real scheduling logic:**

| Case | Expected outcome |
|---|---|
| Invalid civil time, past instant, zero duration, overflow, 129th active request, oversized record | Reject without mutating the earlier schedule. Replacing a valid existing ID at capacity works. |
| Daily 02:30 in Europe/Zurich on 2027-03-28 and 2027-10-31 | Spring 03:30; autumn first 02:30 only. Next day returns to 02:30. |
| Time zone changes, manual clock change, reboot, skipped weekday | Civil times track the device; absolute instant holds; elapsed timers ignore same-boot clock edits. Recover remaining time after boot or mark missed. No replay burst. |
| Replace A, stale broadcast races cancel, duplicate new broadcast | Only one live attempt and one audio owner. A stale button cannot stop its successor. |
| Snooze twice, stale Dismiss, snooze denied, snooze across next repeat | First valid command wins. Failed snooze leaves controls and sound. Crossing a repeat produces one wake-up. |
| Alarms A and B overlap, dismiss A, then disable B | Only one player. B keeps its original deadline. No lingering sound, vibration, focus, wake lock or service. |
| Locked boot twice, unlock mid-ring, boot at +4 and +6 minutes | One recovery within grace, missed outside it. Unlock never duplicates sound. No private labels before unlock. |
| Crash before promotion, during playback, after dismissal or during reminder post | Keep committed schedule. Resume only a live ring for the remaining time. Preserve the next occurrence; never replay consumed reminders. |
| Exact access denied/revoked/regranted, notifications blocked, full-screen denied | Report each independently. No inexact clock. Denied full-screen alone leaves real audio and notification controls. |
| Focus denied/lost, muted alarm stream, DND, missing tone, vibration-only | Respect system policy, never increase volume. Use the packaged tone only for requested sound. Verify the selected vibration behavior. |
| Queue rejection, corrupt store, service start rejected, timeout, user stop | Record failure or expiration, release resources and finish broadcasts. No revival of stopped rings. |

### Physical-device acceptance

1. Use a disposable file-encrypted device with a PIN, no active dependency on a Clock app, audible alarm volume and DND off. Record permissions, next-alarm indicator and selected sound. Confirm Android's next-alarm action opens this app without changing the schedule.
2. Set a wake-up far enough ahead for a reboot, reboot, **do not unlock**, and let the display turn off. Confirm actual looping sound and vibration, generic controls and no private content. Snooze while locked. Hear the second ring, dismiss it while still locked, then unlock. Confirm one finished event and the next repeat. Fail if the unlock itself starts playback.
3. Repeat after ordinary process death, in Doze, while using another app and with full-screen access denied. Exercise notification buttons, lock-screen controls, activity recreation, simultaneous alarms and auto-silence. Check the audio stops and resources are released. Separately exercise force-stop and permission revocation; on relaunch show lost scheduling access or re-arm future valid events.
4. Verify an ordinary reminder posts once without starting audio service or changing the next alarm. Test `android-hello` for absence of the new components. Inspect a release build on a physical device; an emulator screenshot cannot prove sound, vibration or locked boot.

## Verification and documentation required for each change

These are **future checks**, not results of the planning work. Add sibling Rust tests and Kotlin tests for pure calendar and store transitions. Keep Android framework calls in device tests, not assertions on source text. Use the same gallery for UI checks and documentation. Run focused tests after the corresponding implementation lands:

```sh
python3 scripts/test_android_app.py
cargo test -p hobel-cli --lib android
cargo test -p hobel --lib -- app_shortcuts home_widgets alarms background open_url
cargo test -p android-alarm-clock --lib
cargo test -p hobel-notify --lib android_payload
cargo test -p android-gallery --lib
gradle -p crates/hobel/android testDebugUnitTest assembleRelease
```

Name new CLI tests with `android` in their path. Configure JVM test dependencies as test-only. Use the host's Cargo lease wrapper where required. Verify direct script flags with `scripts/android-app`, including an opted-out `examples/android-hello`. From the configured gallery run `hobel run -d android`, `hobel build apk --abi all --release` and `hobel build aab --abi all --release`. Inspect the merged manifest, DEX and resources, including a second app ID. Install a bundle-generated APK and a minified custom AAR consumer. Verify JNI loading and resource lookup in release builds.

| Environment | Required observations |
|---|---|
| API 26–30 | Guard newer service and activity APIs. Check API 26 lock-screen window flags, pin support and legacy resize. |
| API 31–32 | Responsive widget selection, immutable intents, exact special access and denial, immediate foreground notification. |
| API 33–34 | Notification denial independent of exact access, full-screen grant and denial, service type eligibility and fresh-install defaults. |
| API 35–37 | Force-stop versus process kill, foreground promotion before focus, no service launch from boot, actual alarm audio under Android 17 background restrictions, launcher taps and widget memory. Test target 37 separately from running an older target on API 37. |
| Physical device with a second launcher | Visible shortcut ranks, pin decision, actual widget sizing and TalkBack, locked reboot, audible ring, snooze, vibration and dismissal. |

Capture the launcher menu, compact/expanded widgets, permission states and resulting destination on a disposable test profile. Use synthetic data. Save actual event times, requested times, OS version, launcher, package ID, build mode and command results under this plan's `evidence/`. Restore test settings. Report unavailable cases as unverified. Do not treat `adb shell am force-stop` as ordinary process death or headless rendering as launcher evidence.

### App-author documentation to ship

Use the configuration and Rust examples in the design as the starting text. Replace draft snippets with code exercised by the gallery. Include imports, result handling, expected UI and errors. Document all new public items in rustdoc. Update the Android host and example guidance, the CLI config reference, `ANDROID.md`, the notification crate's Android guidance and the iOS/web support notes for unsupported APIs. Add an unreleased changelog entry for each user-visible change.

| Guide in `ANDROID.md` | What a reader should be able to do |
|---|---|
| **Open a session from the launcher** | Add the string/icon and static entry, publish ranked recents, handle cold and warm URLs, pin and invalidate a target. Explain launcher capacity, privacy and unsupported pinning. |
| **Put a card on the home screen** | Register a kind, place two copies, update and clear each, resize, refresh after background sync and protect content on sign-out. Explain why the card accepts a subset of UI. |
| **Build an alarm clock** | Run the standalone example. Arm, edit, disable, inspect, snooze and dismiss. Explain exact access, full-screen eligibility, channel controls, distribution rules, Direct Boot privacy, tone fallback, time zones, missed events and what force-stop prevents. Include the locked-boot test. |
| **Schedule a reminder** | Choose elapsed or calendar time and timing mode, schedule/replace/cancel, open a tapped alert and interpret denied, delayed, missed or interrupted outcomes. Contrast deferrable jobs, notifications and ringing alarms. |
| **Embed the Android host** | Give equivalent script flags and AAR manifest, resources, generated subclass example, callbacks, shrinker rules, consumer build and a troubleshooting checklist. |

At integration run `scripts/file-size.sh`, `python3 scripts/check_artifacts.py .` and `cargo check --workspace --all-targets` once. Confirm a non-Android build and a headless invocation return typed unsupported results. Close the plan only once the examples, device matrix, docs and distribution checks pass. Keep the design current with the delivered APIs.

## Observed results (2026-12-13, CET)

### Automated and packaging checks

- `python3 scripts/test_android_app.py`: 15/15 passed.
- `cargo test -q -p hobel-cli --lib android`: 2/2 passed.
- `cargo test -q -p hobel --lib -- app_shortcuts home_widgets alarms background open_url`: 99/99 passed.
- `cargo test -q -p android-alarm-clock --lib`: 4/4 passed.
- `cargo test -q -p hobel-notify --lib android_payload`: 4/4 passed.
- `cargo test -q -p android-gallery --lib`: 11/11 passed.
- `gradle -p crates/hobel/android testDebugUnitTest assembleRelease`: 23/23 JVM tests passed (16 `AlarmEngineTest`, 5 `HobelWidgetStateTests`, 2 `HobelAlarmOwnershipTest`) and built `hobel-android-release.aar`.
- `cargo check --workspace --all-targets -q`: passed (pre-existing `unused_mut` warning in `vendor/winit`).
- `scripts/file-size.sh`: 0 errors (pre-existing warnings only).
- Release AAB (`android-gallery-all.aab`) and bundletool universal APK (`universal.apk`): both `arm64-v8a` and `x86_64` native libraries, `res/xml/hobel_shortcuts.xml`, and uncompressed (`Stored`, 88,244 bytes) `res/raw/hobel_alarm_bell.wav`.
- Minified, resource-shrunk Gradle AAR consumer (`dev.hobel.consumer`, `minifyEnabled true`, `shrinkResources true`): JNI startup, uncompressed `res/Xz.wav` bell, dynamic shortcuts, cold reminder and cold notification-only alarm verified on emulator.
- Opted-out `examples/android-hello` direct-script APK: manifest contains none of the shortcut, widget, reminder or clock permissions/components.

### API 37 emulator observations (`emulator-5556`, 1080×2400@420, Nexus Launcher)

- **Launcher shortcuts** (`dev.hobel.gallery`, targetSdk 35): static **New session** before first launch (`evidence/static.png`), warm reuse preserving `OrchardDraft` (`evidence/restored.png`), dynamic recents Orchard/Field notes/Sketches (`evidence/recents.png`), pin confirmation (`evidence/pin.png`), eviction preserving pin and deletion disabling pin (`[DisPinIc-rStr]`, `evidence/deleted.png`).
- **Home widgets** (`dev.hobel.gallery`, targetSdk 35): two simultaneous copies, compact/expanded layouts, per-instance Sketches override, dark mode (`evidence/dark.png`), font scale 1.6× ellipsized layout (`evidence/scaled.png`) and working tap routing after font-scale change (`evidence/font-tap.png`).
- **Alarm clock** (`dev.hobel.alarmclock`, targetSdk 35 and targetSdk 37): denial/grant flow (`evidence/denied.png`, `evidence/grants.png`), alarm editor with weekday repeat, next-occurrence preview and tone preview (`evidence/weekly.png`), PIN-locked reboot before first unlock (`RUNNING_LOCKED`, `evidence/locked.png`), two overlapping alarms firing 1 s apart at `09:35:37`/`09:35:38` CET (`evidence/overlap.png`) with single `USAGE_ALARM` `MediaPlayer` (`mutedState:none`), `USAGE_ALARM` vibration and `FOREGROUND_SERVICE_TYPE_SYSTEM_EXEMPTED`, handover on dismissing first (`evidence/handover.png`), full player/focus/vibrator/wake-lock/service cleanup on dismissing second, no duplicate playback on unlock, and Monday weekly alarm preserved.
- **AAR consumer & reminders** (`dev.hobel.consumer`, targetSdk 35): cold exact reminder posted **Review notes** (`evidence/posted.png`) and opened the notification demo on tap (`evidence/clicked.png`); cold wake-up without full-screen opt-in rang with notification controls (`evidence/controls.png`) and released player/service on Dismiss.

### Unverified (unavailable on this host)

- Physical file-encrypted phone: audible alarm sound (emulator uses `-no-audio`), physical vibration, real hardware locked reboot, Doze/force-stop and a second launcher.
- Android API 26–34 phone images (only API 37 phone and API 35 Wear images are installed on this host).
