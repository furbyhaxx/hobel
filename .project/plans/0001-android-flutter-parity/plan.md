---
document:
  type: "plan"
  id: "PLAN-0001"
  title: "Android platform parity toward Flutter-grade usability"
  description: "Close the OS integration, accessibility, tablet/pointer input, keyboard-aware overlay, packaging, and companion-crate gaps on Android"
  status: "draft"
  revision: 1
  created_at: "2026-12-05T13:48:25+01:00"
  updated_at: "2026-12-05T13:48:25+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "initial Android parity plan derived from live APK bring-up and iOS/Android comparison"
      changes: ["created 4-wave, 10-slice execution plan"]
---

## Goal

Bring Rune's Android backend from "renders and takes basic touch/IME in a debug APK" to a full mobile and tablet platform comparable to Rune's iOS shell (`IOS.md`) and close to Flutter's everyday app ergonomics: proper sandbox directories, locales, deep links, system preferences, lifecycle/memory hooks, immediately queryable accessibility, mouse/stylus/tablet/predictive-back input, keyboard-aware modals in `rune-kit`, real APK/AAB/AAR packaging tooling, and Android backends for notifications and media.

## Progress

- **Done:** Core Android S1 shell already in `dev` (`RuneActivity`, `RuneView`, `ANativeWindow` + `Choreographer` `LayerHost`, touch, haptics, `RuneInputConnection`, `RuneSelectionOverlay`, `RuneClipboard`/`RuneClipboardProvider`, SAF document picker, outgoing `ACTION_VIEW` links, Back -> `Key::Escape` + in-activity `PageStack`, Android system fonts, `accesskit_android` TalkBack bridge).
- **Now:** Wave 1 — Slices 1, 2, 3 (app dirs + locale, incoming deep links, system appearance/a11y prefs + lifecycle/memory parity).
- **Next:** Wave 2 — Slices 4, 5, 6 (synchronous a11y activation, tablet/mouse/stylus/predictive-back, keyboard-aware `rune-kit` overlays).
- **Later:** Wave 3 (Slice 7: packaging, AAR/Gradle module, `rune-cli`) and Wave 4 (Slices 8–10: `rune-notify`, `rune-media`, `MessageDialog` + real-device GPU hardening).

## Constraints and what not to do

- **Explicit state machines only.** Keep all Android lifecycle, inset, preference, focus, and back transitions inside `crates/rune/src/platform/android/machine.rs` (`enum State` + pure `step(&mut State, Event) -> Effects<Effect>`). Never scatter booleans or timestamps across JNI handlers.
- **Host-testable Rust first.** Put every pure mapping, parser, sanitizer, and state transition in modules that compile and unit-test on Linux/macOS/Windows without an emulator (mirroring `crates/rune/src/platform/ios/` and existing `*_tests.rs` in `platform/android/`). Keep JNI and Kotlin strictly thin glue.
- **Mirror Rune's iOS and desktop public APIs.** Never invent Android-only public APIs when Rune already has one (`AppDirs`, `rune_i18n::system_languages`, `App::on_open_url`, `App::on_visibility`, `App::on_focus`, `App::on_rest`, `App::on_memory_warning`, `Cx::system_text_scale`, `Cx::system_reduced_motion`, `Cx::system_increased_contrast`, `Cx::accent`, `Cx::keyboard_inset`).
- **Keep `dev.rune` free of AndroidX dependencies** in Waves 1–2 so the Gradle-less build (`kotlinc` + `d8` + `aapt2`) keeps working. AndroidX/Gradle packaging belongs in Slice 7 as an optional library layer.
- **Respect file-size and safety caps.** `AGENTS.md` enforces <= 800 non-test lines per Rust file (1,500 hard cap) and `#![forbid(unsafe_code)]` outside FFI leaf modules. `crates/rune/src/platform/android/page.rs` is already near the ceiling; split new cohesive behavior into sibling modules before growing it.
- **Never break public struct literals.** Types listed in `AGENTS.md` (`AppSpec`, `Env`, `RunOptions`, etc.) take builder methods, never new public fields.
- **Add `changelog/unreleased/<YYYY-MM-DD>-<slug>.md`** for any user-visible or API change. Keep `ANDROID.md` current as each slice lands.
- **Public-repo hygiene.** Never commit local home paths, machine names, tailnet hostnames, credentials, or session IDs (`scripts/check-local.sh` checks this).

---

## Wave 1 — OS and iOS-parity fundamentals (detailed)

### Slice 1: Native Android app directories and system locales

**Current behavior**
- `crates/rune-core/src/dirs.rs:252-268`: Android falls through to the XDG branch (`not(any(macos, ios, windows))`), which looks up `HOME`. Android app sandboxes do not set `HOME`, so `AppDirs::new(...)` returns `None` and `rune_core::prefs::Prefs` cannot persist unless every app manually sets `HOME`/`TMPDIR` at startup.
- `crates/rune-i18n/src/system.rs:3-26`: Android falls through to `posix_languages` (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`), which are unset on Android, so `system_languages()` returns an empty `Vec`.

**Change**
1. In `crates/rune-core/src/dirs.rs`:
   - Add an Android platform base store (`OnceLock` or `RwLock<Option<AndroidBases>>`) populated at host init, holding `files_dir`, `cache_dir`, optional `no_backup_files_dir`, and optional `downloads_dir`.
   - Map Android `AppDirs`:
     - `config` -> `<files_dir>/config/<id>` (or `<files_dir>/<id>/config` — pick one clean layout, document it in the module doc table alongside macOS/Windows/XDG, and honor `RUNE_DIRS_ROOT` first).
     - `data` -> `<files_dir>/data/<id>`
     - `state` -> `<no_backup_files_dir or files_dir>/state/<id>`
     - `cache` -> `<cache_dir>/<id>`
     - `logs` -> `<cache_dir>/<id>/logs` (or `<state>/logs`, matching `AppDirs` expectations)
     - `home` -> `files_dir` (so `AppDirs::home()` returns a valid sandbox path instead of `None`)
     - `downloads` -> app-scoped external downloads dir if available, else `None`.
   - Keep an explicit pure builder `Bases::from_android(AndroidPaths)` that compiles on every host so unit tests verify every field and `RUNE_DIRS_ROOT` precedence on Linux/macOS/Windows.
   - Keep `XDG_*`/`HOME` fallback only if Android paths were never registered (e.g. standalone CLI binary on Termux).
2. In `crates/rune-i18n/src/system.rs`:
   - Add an Android cached locale list (`RwLock<Vec<String>>`) updated by the Android host, plus a pure parser `parse_android_locale_list(tags: &str) -> Vec<String>` for `LocaleList.toLanguageTags()` (comma-separated BCP-47 tags), reusing `normalize_tags`.
   - Expose a small registration helper (e.g. `set_android_languages`) called from `rune`'s Android JNI bridge so `rune-i18n` stays free of JNI dependencies.
3. In `crates/rune/android/src/main/java/dev/rune/RuneView.kt` and `crates/rune/src/platform/android/host/jni.rs`:
   - Before invoking `APP_ENTRY` inside `nativeInit` (critical: apps read `AppDirs` and `system_languages()` during startup!), pass `context.applicationContext.filesDir`, `noBackupFilesDir`, `cacheDir`, `getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS)`, and `resources.configuration.locales.toLanguageTags()` (API 24+, minSdk is 26) to Rust.
   - Re-send locales on `onConfigurationChanged` so live language changes update `system_languages()`.

**Verification**
- Host unit tests in `crates/rune-core/src/dirs.rs` (or sibling `dirs_tests.rs`) and `crates/rune-i18n/src/system_tests.rs`: Android path mapping, `RUNE_DIRS_ROOT` override, empty/duplicate/whitespace locale tag parsing.
- Cross-check: `cargo check --target x86_64-linux-android --target aarch64-linux-android -p rune -p rune-core -p rune-i18n`.
- Emulator check: build `examples/android-hello` or `examples/android-gallery` with `AppDirs::new(...)` and `system_languages()` logged to logcat; confirm non-`None` sandbox paths under `/data/user/0/...` and non-empty locale list (e.g. `["en-US"]`).

**Done when**
- An Android app calling `AppDirs::new`, `Prefs`, and `rune_i18n::system_languages()` in `main` gets valid sandbox paths and the device's BCP-47 locales with zero `HOME` env workarounds.

---

### Slice 2: Incoming deep links and App Links (`App::on_open_url`)

**Current behavior**
- `crates/rune/src/open_url/incoming.rs` delivers incoming links on macOS, Windows, Linux, and iOS (`crates/rune/src/platform/ios/links.rs`).
- `crates/rune/android/src/main/java/dev/rune/RuneActivity.kt` neither inspects `intent?.dataString` in `onCreate` nor overrides `onNewIntent`.
- `crates/rune/src/platform/android/page.rs` (`PageEntry::from_spec`) drops `app.on_open_url` instead of registering it with `open_url::incoming`.

**Change**
1. Extract or share URL sanitization with iOS (`crates/rune/src/platform/ios/links.rs` `sanitize_incoming_url` -> move to `crates/rune/src/open_url/incoming.rs` so iOS and Android share one tested sanitizer).
2. In `crates/rune/src/platform/android/host/jni.rs` and `crates/rune/src/platform/android/`:
   - Register `nativeOpenUrl(url: String)` on `dev.rune.RuneView`.
   - Expose `pub mod android { pub fn handle_open_url(url: &str); }` (mirroring `rune::ios::handle_open_url`) for embedding hosts.
   - Deliver sanitized URLs into `crate::open_url::incoming::receive(url)` and wake the host if idle.
3. In `crates/rune/src/platform/android/page.rs` and `stack.rs`:
   - Wire `app.on_open_url` in `PageEntry` using the same `open_url::incoming` subscription/settle lifecycle as desktop and iOS so:
     - Cold-start links that arrived before the first frame are queued and delivered to the first listening page.
     - Warm links arriving via `onNewIntent` fire immediately on the UI thread and schedule a frame.
     - Dropping/closing a page releases its listener cleanly.
4. In `RuneActivity.kt` and `RuneView.kt`:
   - Add `RuneView.handleOpenUrl(url: String)` calling `nativeOpenUrl(url)`.
   - In `RuneActivity.onCreate`, after `runeView` is constructed, inspect `intent`: if `intent?.action == Intent.ACTION_VIEW`, forward `intent.dataString`.
   - Override `RuneActivity.onNewIntent(intent: Intent)` (`super.onNewIntent(intent)`, `setIntent(intent)`, forward `ACTION_VIEW` `dataString`).
   - Document manifest `<intent-filter>` and `android:launchMode="singleTask"` in `ANDROID.md`.

**Verification**
- Host unit tests covering cold-start queuing before page mount, warm delivery, sanitization rejection (empty, control chars, > 16 KiB, scheme-less), and listener teardown on page close (mirror `crates/rune/src/platform/ios/links_tests.rs`).
- Emulator check: add a custom scheme `<intent-filter>` to `examples/android-gallery` (or a test activity) and fire `adb shell am start -a android.intent.action.VIEW -d "rune://test?from=adb"` both cold and while running; confirm the app receives the URL in `on_open_url`.

**Done when**
- Both cold-launch and warm `ACTION_VIEW` intents (custom schemes and HTTPS App Links) reach `App::on_open_url` reliably on Android, matching `IOS.md`.

---

### Slice 3: System appearance, accessibility preferences, and lifecycle/memory parity

**Current behavior**
- `crates/rune/src/platform/android/page.rs` (`StackEnv`) only propagates `viewport`, `scale`, `dark`, `safe_area`, `keyboard_inset`, `touch_long_press`.
- `crates/rune/src/platform/text_scale.rs` returns `1.0` on Android (ignores `Configuration.fontScale`).
- `crates/rune/src/platform/preferences.rs` has no Android implementation (`reduced_motion`, `increased_contrast` always `false`; system accent stays default).
- `RuneActivity.kt` forwards only `onResume`, `onPause`, `onConfigurationChanged` (dark mode only), and `onDestroy`. It does not forward `onStart`/`onStop`, `onWindowFocusChanged`, or `onTrimMemory`/`onLowMemory`.
- `PageEntry::from_spec` does not store or invoke `App::on_visibility`, `App::on_focus`, `App::on_rest`, or `App::on_memory_warning`, and `emit.rs` does not trim GPU/atlas/text caches on background or memory pressure (unlike `crates/rune/src/platform/ios/driver.rs` `trim_memory`).
- `RuneView.kt:428-438` (API 26–29 fallback) always passes `imeBottom = 0`.

**Change**
1. Mirror `crates/rune/src/platform/ios/machine.rs` and `driver.rs` in `crates/rune/src/platform/android/`:
   - Extend `machine::State` / `Event` / `Effect` with explicit states/events for:
     - `TextScaleChanged(f32)` (sanitized via `crate::platform::text_scale::sanitize`)
     - `ReduceMotionChanged(bool)`
     - `IncreasedContrastChanged(bool)`
     - `AccentChanged(SystemAccent)` (light/dark pair read from Material You `android.R.color.system_accent1_600`/`200` on API 31+ or theme `colorAccent` fallback; pure conversion helper host-tested like `platform/ios/tint.rs`)
     - `VisibilityChanged(bool)` (`onStart` / `onStop`)
     - `FocusChanged(bool)` (`onWindowFocusChanged`)
     - `MemoryWarning { level: u32 }` (`onTrimMemory` for `TRIM_MEMORY_RUNNING_LOW`/`CRITICAL`/`UI_HIDDEN`/`BACKGROUND`+ and `onLowMemory`), emitting `Effect::TrimMemory { all, memory_warning }`
   - On background (`onStop` / `SurfaceDestroyed`), cancel active touches, invoke `on_visibility(false)` and `on_rest`, and trim non-essential GPU/atlas caches (matching `platform/ios/machine.rs`).
   - Wire `app.on_visibility`, `app.on_focus`, `app.on_rest`, `app.on_memory_warning` through `PageEntry` (split lifecycle hook dispatch into a sibling module e.g. `platform/android/lifecycle.rs` so `page.rs` stays under 800 non-test lines).
2. In `RuneActivity.kt` and `RuneView.kt`:
   - Read and forward `resources.configuration.fontScale`, `Settings.Global.getFloat(cr, ANIMATOR_DURATION_SCALE, 1f) == 0f`, high-contrast text setting (safe try/catch for OEM quirks), and dynamic/theme accent ARGB on init, `onResume`, and `onConfigurationChanged`.
   - Forward `onStart`, `onStop`, `onWindowFocusChanged`, `onTrimMemory`, and `onLowMemory` to `RuneView`.
   - On API 26–29, compute approximate IME bottom overlap when `systemWindowInsetBottom` exceeds stable inset bottom (guarded cleanly so API 30+ `WindowInsets.Type.ime()` remains untouched).

**Verification**
- Host unit tests in `crates/rune/src/platform/android/machine_tests.rs`, `stack_tests.rs`, and new `preferences`/`accent` tests: verify every state transition, cache-trim emission on background and memory warning, focus/visibility ordering, and invalid/NaN `fontScale` clamping.
- Emulator check: toggle system font size (`adb shell settings put system font_scale 1.5`), animator scale (`animator_duration_scale 0`), dark mode, background/foreground, and `adb shell am send-trim-memory <pkg> RUNNING_CRITICAL`; confirm callbacks fire and UI rescales cleanly.

**Done when**
- Android matches iOS across system text scale, reduced motion, increased contrast, system accent, visibility/focus/rest/memory-warning hooks, and background cache trimming.

---

## Wave 2 — Accessibility, tablet/pointer/back input, and keyboard-aware UI (detailed)

### Slice 4: Synchronous accessibility activation and live announcements

**Current behavior**
- `crates/rune/android/src/main/java/dev/rune/RuneView.kt` exposes `AccessibilityNodeProvider`, and `crates/rune/src/a11y/android/mod.rs` wraps `accesskit_android::Adapter`.
- However, `crates/rune/src/a11y/mod.rs:130` (`Activation::request_initial_tree`) returns `None` and only wakes the host to build the tree on a later frame.
- TalkBack handles asynchronous `TYPE_WINDOW_CONTENT_CHANGED` events after activation, **but** `uiautomator dump` (and cold accessibility clients) calls `createAccessibilityNodeInfo(HOST_VIEW_ID)` synchronously once and receives `null`, producing an empty accessibility hierarchy.

**Change**
1. In `crates/rune/src/platform/android/a11y.rs` and `crates/rune/src/a11y/android/mod.rs`:
   - Because `native_a11y_create_node_info` and `native_a11y_find_focus` run on the Android UI thread (the same thread that owns `HOST` and `PageStack`), add a synchronous initial-tree fallback: if `host.a11y` has not yet populated `accesskit_android::Adapter`, immediately ask the top page's `RuntimeCore` to build the initial `TreeUpdate` (ensuring at least one layout pass has occurred) and feed it to `Adapter` inside that same call before returning `AccessibilityNodeInfo`.
   - Keep the 100 ms scroll throttle (`a11y/android/throttle.rs`) for steady-state updates so scrolling stays fast.
   - Verify `Tx::announce` (`LiveRegion::Polite` / `Assertive`) emits Android accessibility announcements cleanly (matching iOS `UIAccessibilityPostNotification`).
2. Verify `RuneView.applyNodeFlags` and `focusable.rs` bounds mapping under non-1.0 density and safe-area insets.

**Verification**
- Host unit tests in `crates/rune/src/a11y/android/`: verify first-call synchronous tree population returns non-empty root + child nodes without waiting for an extra frame tick, and subsequent scroll frames still obey the 100 ms throttle.
- Emulator check: launch `examples/android-gallery`, immediately run `adb shell uiautomator dump /dev/tty`, and verify labeled buttons, text fields, and screen coordinates appear in the XML dump without TalkBack turned on.

**Done when**
- `uiautomator dump` sees the live Rune widget tree on the first query, and TalkBack exploration + announcements work on the emulator.

---

### Slice 5: Tablet, mouse, stylus, multi-window, and predictive back

**Current behavior**
- `RuneView.kt` only overrides `onTouchEvent` (every motion event is fed into `nativeTouch`), `dispatchKeyEvent`, and `dispatchHoverEvent` (TalkBack only).
- Mouse hover, scroll wheels, trackpads, secondary-button context clicks, and stylus hover/tilt/pressure are ignored.
- `RuneActivity.kt` registers an API 33 `OnBackInvokedCallback` as a single discrete press, without API 34+ `OnBackAnimationCallback` progress/cancel feedback.

**Change**
1. In `RuneView.kt` and `crates/rune/src/platform/android/`:
   - Override `onGenericMotionEvent(event: MotionEvent)`:
     - `ACTION_SCROLL`: forward `AXIS_VSCROLL` / `AXIS_HSCROLL` (scaled by `ViewConfiguration.getScaledVerticalScrollFactor` / horizontal) into `Runtime::scroll`.
     - `ACTION_HOVER_MOVE` / `ACTION_HOVER_ENTER` / `ACTION_HOVER_EXIT` (when `accessibilityManager?.isTouchExplorationEnabled != true`): forward into Rune pointer move / leave so hover states and tooltips work with Bluetooth/USB mice, Chromebooks, and styluses.
   - In `onTouchEvent`, distinguish `MotionEvent.TOOL_TYPE_MOUSE` (and button state: primary / secondary / middle) from finger touch so right-click opens context menus instead of synthesizing a touch press.
   - Ensure `onConfigurationChanged` and `surfaceChanged` handle split-screen / freeform multi-window resizes and orientation switches cleanly without dropping focus or IME composition.
2. Predictive Back (API 34+):
   - Add an explicit back-gesture state in `machine.rs` (or a small sibling `back.rs` module) and register `OnBackAnimationCallback` on API 34+ in `RuneActivity.kt` (falling back to `OnBackInvokedCallback` on API 33 and `onBackPressed` on API 26–32). When the top page can pop or close a modal, consume the gesture; when on root with nothing to dismiss, let Android animate back-to-home smoothly.

**Verification**
- Host unit tests for pointer/mouse/wheel translation, secondary-click routing, multi-window resize preserving IME/focus, and predictive-back state transitions.
- Emulator check (phone + tablet AVD): verify mouse wheel scroll, hover highlight, right-click menu, orientation rotation, and split-screen resize on `examples/android-gallery`.

**Done when**
- Tablets, Chromebooks, mice, and styluses behave naturally on Android, and API 34+ back gestures integrate cleanly.

---

### Slice 6: Keyboard-aware overlays in `rune-kit`

**Current behavior**
- `crates/rune-kit/src/overlays/dialog.rs` centers dialogs inside the full viewport without considering `Cx::safe_area()` or `Cx::keyboard_inset()`. On Android (and iOS), opening a dialog with a text input puts its footer buttons behind the soft keyboard.

**Change**
1. Audit `crates/rune-kit/src/overlays/` (`dialog.rs`, sheets, popovers, menus, file picker) for `safe_area` and `keyboard_inset`.
2. In `Dialog::build` (and any sibling modal overlay):
   - Read `cx.safe_area()` and `cx.keyboard_inset()` (passing `Cx` or reading insets via the existing overlay layout hook — keep the public signature backwards-compatible or check all callers in the workspace).
   - Pad the modal backdrop container by `[top, right, bottom.max(keyboard_inset), left]` so dialogs automatically lift above the soft keyboard and clamp their max height to the visible area above the keyboard, allowing the body's scroll view to scroll.
3. Add a dialog-with-text-input scene to `examples/android-gallery` to prove it live.

**Verification**
- Unit tests in `crates/rune-kit/src/overlays/dialog_tests.rs`: render a `Dialog` with `keyboard_inset = 300.0` and assert the dialog bottom edge stays above `viewport_h - 300.0` and stays within safe-area insets.
- Emulator check: open the dialog in `examples/android-gallery`, tap the text input so the soft keyboard rises, and confirm the dialog footer buttons stay visible and tappable above the keyboard.

**Done when**
- Modals in `rune-kit` never hide their inputs or action buttons behind the Android/iOS soft keyboard.

---

## Wave 3 — Production packaging, AAR/Gradle host, and `rune-cli` (medium detail)

### Slice 7: `scripts/android-app`, reusable `dev.rune` Android library, and `rune-cli` Android support

**Current behavior**
- `scripts/android-run.sh` only builds workspace `examples/*` into a single-ABI debug APK and regenerates a fresh random `debug.keystore` on every run (`scripts/android-run.sh:129-130`), which breaks `adb install -r` across builds due to signature mismatch.
- `crates/rune/android/` is raw Kotlin files with no Gradle/AAR build metadata (unlike `ios/RuneView/Package.swift`).
- `crates/rune-cli` (`args.rs`) has only `new`, `dev`, `check`, `doctor` — no Android build/run/package workflow.
- `App::try_run` / `run_windows` returns immediately on Android (unlike blocking desktop), with no shared exit-lifecycle warning in rustdoc.

**Change**
1. Fix `scripts/android-run.sh` immediately to reuse a persistent debug keystore (`~/.android/debug.keystore`, creating it only if missing).
2. Add `scripts/android-app` (mirroring `scripts/ios-app`):
   - Works on external app crates (`--manifest-path` / path arg), not just `examples/`.
   - Supports `--abi arm64-v8a|x86_64|all` (fat multi-ABI APK), `--release` (with stripped `.so` + `check_android_so.py`), `--app-id`, `--name`, `--version-code`, `--version-name`, `--icon <png>` (mipmap generation), release keystore flags (`--ks`, `--ks-alias`, `--ks-pass`), `--aab` (via `bundletool` when installed), and `--install`.
3. Add an optional Gradle / AAR library wrapper under `crates/rune/android/` (mirroring `ios/RuneView/`) so standard Android Studio / Gradle projects can depend on `dev.rune` cleanly while keeping the Gradle-less script path intact.
4. Wire `rune android build` / `rune android run` (and `rune doctor` Android SDK/NDK/target checks) in `crates/rune-cli`.
5. Document the `App::try_run` / `run_windows` non-blocking return contract clearly in `ANDROID.md` and `App::try_run` rustdoc.

**Verification**
- `scripts/android-app examples/android-gallery --abi all --release --icon ...` builds a multi-ABI release APK passing `check_android_so.py` and `apksigner verify`.
- Two consecutive `scripts/android-run.sh` installs succeed with `adb install -r` (same signing key).
- `rune doctor` reports Android SDK, NDK, and installed Rust Android targets cleanly.

**Done when**
- An external app (like OpenCode) can build signed debug and release multi-ABI APKs/AABs using Rune's own script/CLI instead of maintaining a hand-rolled packaging script.

---

## Wave 4 — Companion crates and real-device hardening (sparse roadmap)

### Slice 8: Native Android notifications (`crates/rune-notify`)
- Implement `crates/rune-notify/src/android.rs` + `RuneNotify.kt` using `NotificationManager` / `NotificationChannel`, API 33+ `POST_NOTIFICATIONS` permission check/request, inline actions, and `PendingIntent` tap delivery back into `rune_notify::Click` (via `RuneActivity.onNewIntent` / `onCreate`).
- Unit-test channel/action/intent payload formatting on host; verify live notification post + tap round-trip on the emulator.

### Slice 9: Native Android media (`crates/rune-media`)
- Audio output (`AAudio` via NDK C API, API 26+) backing `AudioOutput`.
- Microphone capture (`AAudio` input or `AudioRecord` via JNI + `RECORD_AUDIO` permission handling) backing `Recorder`.
- Video decode (`AMediaCodec` + `SurfaceTexture` / `AHardwareBuffer` zero-copy texture import into `wgpu` Vulkan where supported, with CPU fallback) backing `Video` / `Player` / `Thumbnails`.

### Slice 10: Native `MessageDialog`, GPU hardening, and full emulator/device QA
- `crates/rune/src/message_dialog/android.rs`: native `AlertDialog` when an Activity is live (non-blocking callback or safe fallback when no Activity is attached).
- `crates/rune-gpu/src/pick.rs`: audit Android adapter selection so Vulkan is preferred cleanly before probing downlevel GLES adapters that fail `max_compute_workgroups_per_dimension` (eliminating noisy startup warnings on emulators and validating on Adreno/Mali GPUs).
- Expand `examples/android-gallery` into a single showcase covering every Wave 1–4 capability (dirs, locales, deep links, text scale, reduced motion, accent, memory warning, a11y tree, keyboard-aware dialog, mouse/stylus, notifications, media).

---

## Verification gate (per slice)

Run before every commit on `dev`:

```sh
bash scripts/check-local.sh
cargo test -p rune -p rune-core -p rune-i18n -p rune-kit --features rune-kit/markdown,rune-kit/mermaid
cargo check --target x86_64-linux-android -p rune -p rune-kit -p rune-core -p rune-i18n
cargo check --target aarch64-linux-android -p rune -p rune-kit -p rune-core -p rune-i18n
```

For slices touching `crates/rune/android/` or JNI (`Slices 1–8`), also build, verify symbols (`scripts/check_android_so.py`), install, and test live on an Android emulator (`scripts/android-run.sh` + `adb logcat -s Rune`).
