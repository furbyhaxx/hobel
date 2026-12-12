---
document:
  type: "plan"
  id: "PLAN-0016"
  title: "Implement Android launcher shortcuts, home widgets and alarms"
  description: "Build and verify the Android integrations through the gallery, CLI, Gradle-free packager and AAR."
  status: "draft"
  revision: 1
  created_at: "2026-12-12T20:42:49+01:00"
  updated_at: "2026-12-12T20:42:49+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Turn the Android design into testable changes"
      changes: ["Define dependencies, gallery flows, regression cases, documentation and release checks"]
---

# Implement Android launcher shortcuts, home widgets and alarms

Build the [proposed Android APIs and example](../../designs/0001-android-home-and-alarms.md) in the existing Android gallery. An app author should be able to ship all three using Rust, app resources and `Hobel.toml`, without writing Kotlin or adopting Gradle. The AAR must offer the same behavior to custom hosts.

- **Done:** source review, Android API research, SDK signature and JVM daylight-saving probes. No implementation or device verification yet.
- **Now:** deliver the static **New session** action end to end. Prove cold launch and warm draft preservation before adding more entry points.
- **Next:** publish and pin recents. In parallel after the shared packaging work, build the widget and alarm paths. Finish with the combined app and distribution checks.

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

## 4. Timed reminders and Clock

This work also branches from step 1. The integration owner adds independent `alarms`, `exact_alarms` and `clock_handoff` capabilities to `[app.capabilities]`, corresponding driver flags and manifest tests. Use private receivers. Bind the private recovery job with `android.permission.BIND_JOB_SERVICE`. Reserve a job identity that cannot replace an app job; use an isolated job namespace where supported, or allocate an unused ID and guard collisions with the existing scheduler on older systems. Preserve existing job IDs.

- Add `alarms.rs`, `bridge/alarms.rs`, `HobelAlarms.kt`, receiver, recovery and store classes. Implement `Alarm::new`, `When::{at,after,daily_local,weekly_local}`, four timing modes, optional sound/body, `schedule`, `cancel`, `list`, `exact_access`, `open_exact_settings` and `open_clock`. Use the design's wakeup mappings. Clock dispatch requires a foreground gesture and a visible confirmation screen. Never imply Clock accepted or saved a request.
- Use one serialized, versioned store. Validate against the current clock, access and channel before replacing an existing schedule. Derive a unique pending intent per generation and occurrence. Stage, arm, promote, then retire the old request. Persist cancellation and consumption before external effects. Ignore stale tokens. Resolve civil time with `java.time` on Android. Reconcile future work on boot after unlock, update, clock/zone change, foreground and renewed access. Keep ordinary late deliveries distinct from missed events after loss.
- Split the context-only notification builder/poster out of `HobelNotify.kt`. Share the existing tag, click, reserved-key and channel conventions with `crates/hobel-notify/src/android_payload.rs`. Test parity across JNI and cold receiver posting. A receiver posts from stored content, without loading Rust. Use an immutable explicit broadcast, short bounded wake lock and `goAsync` completion on every path. Recover interrupted work without repeating an already consumed alert. A blocked post must not erase future recurrences.
- Add **Reminders** to the gallery. Show notification permission and exact access separately. Let the user schedule a short countdown, daily or weekly local time, replace, cancel, view next fire and last result, opt into exact access, or open Clock. Merge reminder taps into the existing `notify_scene` click dispatcher. Recheck access after returning from Settings.

**Prove with injected clocks and fault points in the real scheduling logic:**

| Case | Expected outcome |
|---|---|
| Invalid civil time, past instant, zero duration, overflow, 129th active request, oversized record | Reject without mutating the earlier schedule. Replacing a valid existing ID at capacity works. |
| Daily 02:30 in Europe/Zurich on 2027-03-28 and 2027-10-31 | Spring 03:30; autumn first 02:30 only. Next day returns to 02:30. |
| Time zone changes, manual clock change, reboot, skipped weekday | Civil times track the device; absolute instant holds; elapsed timers ignore same-boot clock edits. Recover remaining time after boot or mark missed. No replay burst. |
| Replace A, old broadcast races cancel, duplicate new broadcast | Stale generation never posts. At most one post attempt for the active occurrence. |
| Crash before promote, after consume, during post or next arm | Restore the committed schedule, mark uncertain delivery, keep next recurrence, no double alert. |
| Permission denied, revoked or regranted; channel disabled; DND | No silent timing downgrade, no automatic prompt. Persist blocked outcome. Recheck before rearming. Sound follows system policy. |
| Queue rejection, corrupt store, OS rejection, missing Clock handler | Return typed errors; release lock and finish broadcast. Do not report success or drop unrelated valid records. |

**Exit:** observe a real alarm after normal process death, tap it cold, verify the expected record, and check replacement and cancellation in the OS. Exercise idle, reboot with unlock, permission revocation/regrant and force-stop separately. The Clock demo must stop at the system confirmation screen unless a tester chooses to save it.

## Verification and documentation required for each change

These are **future checks**, not results of the planning work. Add sibling Rust tests and Kotlin tests for pure calendar and store transitions. Keep Android framework calls in device tests, not assertions on source text. Use the same gallery for UI checks and documentation. Run focused tests after the corresponding implementation lands:

```sh
python3 scripts/test_android_app.py
cargo test -p hobel-cli --lib android
cargo test -p hobel --lib -- app_shortcuts home_widgets alarms background open_url
cargo test -p hobel-notify --lib android_payload
cargo test -p android-gallery --lib
gradle -p crates/hobel/android testDebugUnitTest assembleRelease
```

Name new CLI tests with `android` in their path. Configure JVM test dependencies as test-only. Use the host's Cargo lease wrapper where required. Verify direct script flags with `scripts/android-app`, including an opted-out `examples/android-hello`. From the configured gallery run `hobel run -d android`, `hobel build apk --abi all --release` and `hobel build aab --abi all --release`. Inspect the merged manifest, DEX and resources, including a second app ID. Install a bundle-generated APK and a minified custom AAR consumer. Verify JNI loading and resource lookup in release builds.

| Environment | Required observations |
|---|---|
| API 26–30 | No newer API linkage at startup, pin support detection, legacy resize, exact timing without the newer settings flow. |
| API 31–32 | Responsive widget selection, immutable intents, exact special access and denial. |
| API 33–34 | Notification denial independent of exact access, fresh-install exact access denied where applicable. |
| API 35–37 | Force-stop versus process kill, launcher and notification taps under current launch rules, widget updates without bitmap growth. Record device API and app target separately. |
| Physical device with a second launcher | Visible shortcut ranks, user pin decision, actual widget sizing and TalkBack, screen-off delivery. |

Capture the launcher menu, compact/expanded widgets, permission states and resulting destination on a disposable test profile. Use synthetic data. Save actual event times, requested times, OS version, launcher, package ID, build mode and command results under this plan's `evidence/`. Restore test settings. Report unavailable cases as unverified. Do not treat `adb shell am force-stop` as ordinary process death or headless rendering as launcher evidence.

### App-author documentation to ship

Use the configuration and Rust examples in the design as the starting text. Replace draft snippets with code exercised by the gallery. Include imports, result handling, expected UI and errors. Document all new public items in rustdoc. Update the Android host and example guidance, the CLI config reference, `ANDROID.md`, the notification crate's Android guidance and the iOS/web support notes for unsupported APIs. Add an unreleased changelog entry for each user-visible change.

| Guide in `ANDROID.md` | What a reader should be able to do |
|---|---|
| **Open a session from the launcher** | Add the string/icon and static entry, publish ranked recents, handle cold and warm URLs, pin and invalidate a target. Explain launcher capacity, privacy and unsupported pinning. |
| **Put a card on the home screen** | Register a kind, place two copies, update and clear each, resize, refresh after background sync and protect content on sign-out. Explain why the card accepts a subset of UI. |
| **Schedule a reminder** | Choose elapsed or calendar time and timing mode, explain both permissions, schedule/replace/cancel, open a tapped alert and interpret denied, delayed, missed or interrupted outcomes. Contrast jobs, reminders and Clock. |
| **Embed the Android host** | Give equivalent script flags and AAR manifest, resources, generated subclass example, callbacks, shrinker rules, consumer build and a troubleshooting checklist. |

At integration run `scripts/file-size.sh`, `python3 scripts/check_artifacts.py .` and `cargo check --workspace --all-targets` once. Confirm a non-Android build and a headless invocation return typed unsupported results. Close the plan only once the examples, device matrix, docs and distribution checks pass. Keep the design current with the delivered APIs.
