---
document:
  type: "handoff"
  id: "HO-android-flutter-parity"
  title: "Handoff: level up Rune Android support toward Flutter parity"
  description: "Cold-start brief for an independent agent executing PLAN-0001 on rune-framework"
  status: "published"
  revision: 1
  created_at: "2026-12-05T13:48:25+01:00"
  updated_at: "2026-12-05T13:48:25+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "initial handoff prepared after OpenCode Android APK bring-up"
      changes: ["created cold-start handoff for PLAN-0001"]
---

## Goal

Execute `.project/plans/0001-android-flutter-parity/plan.md` (`PLAN-0001`) slice by slice to bring Rune's Android support from an early S1 shell to iOS-level completeness and close to Flutter parity for real mobile and tablet apps.

## Current state

- **Repo:** `rune-framework` (remotes: `origin` = internal fork, `upstream` = public `anomalyco/rune`).
- **Branch:** `dev`, base commit `1a8c2c843` (`fix: keep paint keep self-check strict in tests only`), plus the commit adding `.project/` with `PLAN-0001` and this handoff.
- **Branch rule:** `dev` is fast-forward-only. Never force-push or rewrite history. Never push to `origin` or `upstream` without explicit user approval.
- **Public-repo note:** `AGENTS.md` carries upstream's "This repo is public" hygiene rules. Keep all commits free of local home paths, machine names, tailnet hostnames, credentials, and session IDs. Do not include `.project/handoff/` in any PR sent to `upstream`.

## What already works on Android (do not rebuild)

Verified in code and tested live on an x86_64 emulator via a downstream Rune app:

- **Core host:** `crates/rune/android/src/main/java/dev/rune/{RuneActivity,RuneView,RuneInputConnection,RuneSelectionOverlay,RuneClipboard,RuneClipboardProvider}.kt` + `crates/rune/src/platform/android/`.
- **Rendering & lifecycle:** `ANativeWindow` + `Choreographer` over `rune::embed::LayerHost` (Vulkan + GLES downlevel fallback), `surfaceDestroyed`/`surfaceCreated` round-trips, dark mode, translucent surfaces, `Cx::safe_area()`, separate `Cx::keyboard_inset()`.
- **Input & editing:** multi-touch, haptics, `RuneInputConnection` (IME + autocorrect + surrounding text), native selection handles + floating toolbar (`RuneSelectionOverlay`), clipboard (text/HTML/sensitive/images).
- **System hooks already wired:** SAF file picker (`Tx::pick_file`, `pick_files`, `pick_save_file`), outgoing links (`Tx::open_url` via `Intent.ACTION_VIEW`), Back -> `Key::Escape` + in-activity multi-window `PageStack`, Android system fonts (`rune-text`), and `accesskit_android` TalkBack adapter (`crates/rune/src/a11y/android/`).

## Open work and recommended order

Follow `.project/plans/0001-android-flutter-parity/plan.md` in wave order. Commit after each slice and update the **Progress** section of `PLAN-0001` in the same commit as the code.

1. **Wave 1 (start here — biggest unblocker for downstream apps):**
   - **Slice 1:** Native Android `AppDirs` (`crates/rune-core/src/dirs.rs`) + `LocaleList` (`crates/rune-i18n/src/system.rs`), populated in `RuneView` / `nativeInit` **before** `APP_ENTRY` runs.
   - **Slice 2:** Incoming deep links (`App::on_open_url`) via `RuneActivity.onCreate` + `onNewIntent` -> `RuneView.handleOpenUrl` -> `open_url::incoming` (mirror `crates/rune/src/platform/ios/links.rs`).
   - **Slice 3:** System appearance & accessibility prefs (`fontScale`, `ANIMATOR_DURATION_SCALE`, high-contrast text, Material accent) + lifecycle/memory hooks (`onStart`/`onStop`, `onWindowFocusChanged`, `onTrimMemory`/`onLowMemory` -> `on_visibility`, `on_focus`, `on_rest`, `on_memory_warning`, GPU/atlas cache trim), mirroring `crates/rune/src/platform/ios/{machine,driver,tint,view}.rs`.
2. **Wave 2 (accessibility, tablets, modals):**
   - **Slice 4:** Synchronous first-query accessibility tree build in `platform/android/a11y.rs` so `uiautomator dump` sees nodes immediately (plus verify `LiveRegion` announcements).
   - **Slice 5:** Mouse hover/wheel/buttons (`onGenericMotionEvent`), stylus metadata, multi-window/foldable resize, and API 34+ predictive back (`OnBackAnimationCallback`).
   - **Slice 6:** Keyboard-aware `rune-kit` overlays (`crates/rune-kit/src/overlays/dialog.rs` and siblings honoring `safe_area` + `keyboard_inset`).
3. **Wave 3 (tooling):**
   - **Slice 7:** Persistent debug keystore fix in `scripts/android-run.sh`, full `scripts/android-app` (mirroring `scripts/ios-app` for external apps, multi-ABI, release signing, icons, AAB), reusable Gradle/AAR library under `crates/rune/android/`, `rune-cli` Android commands, and `App::try_run` non-blocking docs.
4. **Wave 4 (companion crates & real-device polish):**
   - **Slice 8:** `rune-notify` Android backend (`NotificationManager`, channels, `POST_NOTIFICATIONS`, tap intents).
   - **Slice 9:** `rune-media` Android backends (AAudio output, mic recorder, `AMediaCodec`/surface video).
   - **Slice 10:** `MessageDialog` (`AlertDialog`), Android Vulkan-first GPU selection cleanup (`crates/rune-gpu/src/pick.rs`), and full `examples/android-gallery` verification.

## Reference files to read first

Before editing, read these iOS counterparts in `rune-framework` — Android should match their exact architecture and public API contracts:

- `IOS.md` and `ANDROID.md`
- `crates/rune/src/platform/ios/machine.rs` and `driver.rs` (lifecycle, memory trim, appearance prefs)
- `crates/rune/src/platform/ios/links.rs` and `links_tests.rs` (incoming URL sanitization & delivery)
- `crates/rune/src/platform/ios/tint.rs` (light/dark `SystemAccent` pairing)
- `crates/rune/src/platform/android/{machine,page,stack,a11y}.rs` and `host/{mod,jni,emit}.rs`
- `crates/rune/android/src/main/java/dev/rune/{RuneActivity,RuneView}.kt`

## Settled decisions and why

- **Mirror `platform/ios/` rather than inventing Android-only APIs:** downstream apps (`opencode-rs-app` and others) write one shared Rust codebase across desktop, web, iOS, and Android.
- **No AndroidX in `crates/rune/android/src/main/java/dev/rune/` during Waves 1–2:** keeps the fast, Gradle-less `kotlinc` + `d8` + `aapt2` build working for rapid iteration and CI.
- **Pure `rune::machine` state machines + host unit tests:** most regressions can be caught in milliseconds with `cargo test` on Linux/macOS before touching an emulator.
- **Keep `ANDROID.md` and `changelog/unreleased/` updated per slice:** downstream apps pin `dev` revs and depend on those notes.

## Known traps

1. **`scripts/android-run.sh` generates a brand-new random keystore on every run** (`lines 129-130`), causing `adb install -r` to fail with `INSTALL_FAILED_UPDATE_INCOMPATIBLE` unless you uninstall first or fix it to reuse `~/.android/debug.keystore`.
2. **`crates/rune/src/platform/android/page.rs` is already 976 lines** (close to the 800 non-test line warning in `scripts/file-size.sh`). Extract new helpers/hooks into sibling modules rather than growing `page.rs`.
3. **`Activation::request_initial_tree()` in `crates/rune/src/a11y/mod.rs:130` returns `None`** and wakes the host asynchronously. That is why `uiautomator dump` currently sees an empty tree on Android — Slice 4 must sync synchronously on the UI thread inside `native_a11y_create_node_info` when the adapter is not yet initialized.
4. **Startup order in `nativeInit`:** `RuneView` calls `nativeInit()`, which invokes `APP_ENTRY` immediately. App dirs (Slice 1) and initial locales/prefs MUST be populated before `APP_ENTRY` runs.
5. **Emulator GPU quirk:** the Android emulator's GLES adapter fails `max_compute_workgroups_per_dimension` and falls back to Vulkan (`gfxstream`). Expect that log line until Slice 10 cleans up adapter priority; verify Vulkan rendering works and never force GLES-only.
6. **Build environment & processes:** if building on a Kache-managed host, run `cargo` inside `kache targets lease -- ...` so `target/` is not reclaimed mid-build, and always stop any emulator you start when done.
7. **Always run `scripts/check-local.sh` and `scripts/check_android_so.py`:** `check_android_so.py` catches missing `JNI_OnLoad` or unresolved symbols (like `mi_collect`) before you ever deploy to a device.

## Cleanup when done

When all planned work is merged, delete both `.project/handoff/android-flutter-parity.md` and `.project/plans/0001-android-flutter-parity/` in the final commit with `Artifact-Deleted:` and `Reason:` trailers.
