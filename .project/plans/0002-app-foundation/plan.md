---
document:
  type: "plan"
  id: "PLAN-0002"
  title: "App foundation for Android, Desktop, and Web (OpenAudible & OpenNotes)"
  description: "Adaptive mobile/desktop rune-kit, overlay ergonomics, audio/OS services, and test/preview DX to prove Rune with OpenAudible and OpenNotes."
  status: "draft"
  revision: 1
  created_at: "2026-12-07T14:41:08+01:00"
  updated_at: "2026-12-07T14:41:08+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "initial Phase 1 foundation plan scoped to Android, Desktop, and Web ahead of OpenAudible and OpenNotes"
      changes: ["created"]
---

## Goal

Give Rune the app-layer foundation needed to build polished cross-platform apps (Android + Desktop + Web) as fast as or faster than Flutter, then validate it end-to-end with two external proving apps:

1. **OpenAudible** — an Audiobookshelf client (Android + Desktop + Web) exercising 120 Hz audio playback, background media controls, draggable sheets, large virtualized cover grids/chapter lists, and secure token storage.
2. **OpenNotes** — an offline-first notes app (Android + Desktop + Web) exercising rich `TextEdit` + Markdown, IME/keyboard ergonomics, pull-to-refresh, swipe actions, sharing, and long-document editing.

Documentation and the Rune Book stay deferred until both proving apps shake out the public APIs (only terse rustdoc and platform README updates land with each slice).

## Target parity scope

- **Primary targets:** Android, Linux/macOS/Windows Desktop, and Web (`wasm32`).
- **iOS:** kept compiling and non-regressing on shared code, not blocking this wave.
- **Proving apps location:** external repositories created via `rune new` (dogfooding downstream Cargo pin/patch setup and `rune android` / `rune web` workflows).

## Progress

- **Done:** none yet (plan created).
- **Now:** Wave 1 — S1 (overlay host + touch density), S2 (icons crate), S3 (pure-Rust audio playback + pitch-preserving speed), S4 (Android Keystore + public permissions + Share sheet).
- **Next:** Wave 2 — S5 (`Navigator` + `B-0002` predictive back), S6 (adaptive `Scaffold` + `BottomSheet` + mobile widgets), S7 (Android `AudioFocus` + `MediaSession` + `ForegroundService`), S8 (`rune::test` + `rune dev` mobile preview + `rune web`/`rune audit`).

---

## Wave 1 — Independent primitives (parallel, disjoint write paths)

### S1 — Ergonomic overlay collection & touch density (`crates/rune`, `crates/rune-kit`)

**Current behavior:**
- Every `rune-kit` overlay (`Dialog`, `Popover`, `Menu`, `Select`, `Combobox`, `Tooltip`, `HoverCard`) requires callers to thread `layer: &mut Vec<El>` through view functions and wrap the root in `rune_kit::root(body, layer)` (`crates/rune-kit/src/overlays/overlay.rs`, `crates/rune-kit/src/overlays/dialog.rs`).
- `Kit::metrics` (`crates/rune-kit/src/tokens/metrics.rs`) defaults to desktop macOS sizes (24 pt buttons, 28 pt fields/rows, 20 pt dialog close buttons, 16 pt checkboxes) even when `cx.touch_controls()` is `true`.

**Change:**
- Add a view-scoped overlay collector on `Cx<S>` (`Cx::push_overlay(&mut self, el: El)` + internal drain in `RuntimeCore::measure` / `crates/rune/src/runtime/commit/flatten.rs` so overlays mount at the root layer above content automatically, preserving existing z-order and focus/modal semantics).
- Add `.mount(&kit, cx)` (or `.build_in(&kit, cx)`) convenience methods alongside existing `.build(&kit, &mut layer)` on `rune-kit` overlays so existing callers stay untouched and new components (`BottomSheet`, `Scaffold`, mobile menus) need zero `&mut Vec<El>` plumbing.
- Add `Kit::for_cx(dark, cx)` / `Metrics::touch(k)` in `crates/rune-kit/src/tokens/metrics.rs` so touch environments (`cx.touch_controls() == true`) automatically get ≥44–48 dp hit targets on buttons, icon buttons, fields, switches, checkboxes, dialog close buttons, and popup rows without changing desktop defaults.

**Non-goals:**
- Do not break or remove existing `.build(&kit, &mut layer)` methods or `rune_kit::root`.

**Verification:**
- Unit + headless integration tests in `crates/rune` (overlays pushed via `Cx` paint above clipped parents, trap modal focus, dismiss on Escape, and preserve `RUNE_PAINT_KEEP_STRICT=1`).
- `crates/rune-kit` tests proving `Kit::for_cx` yields ≥44 pt interactive targets when `PrimaryPointer::Touch` is active and preserves desktop metrics when `PrimaryPointer::Hover`.

**Done when:**
- `cargo test -p rune -p rune-kit --features rune-kit/markdown,rune-kit/mermaid` and `cargo check-wasm` pass with `RUNE_PAINT_KEEP_STRICT=1`.

---

### S2 — General-purpose icon catalog (`crates/rune-icons`)

**Current behavior:**
- `crates/rune-kit/src/tokens/glyphs.rs` ships only ~27 geometric UI glyphs; `themes/opencode` has ~60 IDE-specific icons. Apps building media players, note editors, or mobile navigation have to source and hand-wrap SVGs for every common icon.

**Change:**
- Create a lean workspace crate `crates/rune-icons` (no Rune runtime dependency beyond `rune-core` / `rune-text`'s `Icon` struct, `#![forbid(unsafe_code)]`) bundling curated MIT/ISC Lucide SVG icon definitions as `pub static` `Icon` constants (navigation, media playback, audio/book, notes/editor, files/sync, settings, status — target ~150–250 clean icons, grouped by category or flat sorted constants).
- Document attribution in `THIRD_PARTY_NOTICES.md`.
- Add an optional `icons` re-export or keep `rune-icons` a standalone companion crate apps add to `Cargo.toml`.

**Non-goals:**
- Do not pull thousands of unused icons into `crates/rune` default builds; keep compilation fast and binary size dead-code-eliminated.

**Verification:**
- Unit test verifying every icon has non-empty valid SVG path data and rasterizes cleanly through `rune-text` (`Icon` pipeline) without panics or empty bounds.
- `cargo test -p rune-icons` and `cargo check-wasm`.

**Done when:**
- `rune-icons` builds cleanly on native and `wasm32`, passes `scripts/file-size.sh`, and covers every icon needed by `Scaffold`, `BottomSheet`, OpenAudible, and OpenNotes.

---

### S3 — Cross-platform audio decode + pitch-preserving playback speed (`crates/rune-media`)

**Current behavior:**
- `crates/rune-media/src/video/mod.rs` compiles Linux `Player` to `unsupported.rs`, so `Player::audio(...)` fails on Linux desktop even though `AudioOutput` works via PulseAudio/ALSA (`crates/rune-media/src/audio/linux/`).
- `crates/rune-media/src/video/android/mod.rs:35` rejects custom HTTP headers (`Authorization: Bearer ...`) because Android NDK `AMediaExtractor` does not support them.
- `crates/rune-media/src/video/android/audio.rs:134-143` implements playback `rate != 1.0` via nearest-neighbor sample skipping, which shifts pitch ("chipmunk effect") at audiobook speeds (1.25x–2.5x).

**Change:**
- Extend `crates/rune-media` with a shared pure-Rust audio playback backend (`symphonia` — already a dependency in `crates/rune-media/Cargo.toml` for `ogg-audio` — plus `opuscule`) feeding Rune's existing `AudioOutput` on Linux and Android:
  - Formats: MP3, M4A/M4B (MP4/AAC), Ogg Vorbis, Ogg/WebM Opus, FLAC, WAV.
  - Sources: local files and HTTP(S) URLs with custom request headers (`Player::request(url).header(...)`) and range-seek support for long audiobooks.
  - Pitch-preserving time-stretching (WSOLA / Sonic-style overlap-add) for `0.5x..=3.0x` playback rate with clean bypass at `rate == 1.0`.
  - Chapter/duration metadata surfacing where containers provide it, without blocking the UI thread.
- Keep `Player::audio` API surface unified across Linux, Android, macOS, Windows, and Web; keep Android video decoding on NDK while routing Android `Kind::Audio` (and audio tracks needing custom headers or time-stretch) through the clean audio pipeline.

**Non-goals:**
- Do not implement DRM (Widevine/FairPlay) or Linux video decoding in this slice.

**Verification:**
- Deterministic unit tests (off-device, using `AudioOutput::open_silent`): decode MP3/AAC/OGG/FLAC/WAV fixtures, seek, verify pitch-preserving time-stretcher output length and continuity at `0.75x`, `1.0x`, `1.5x`, `2.0x` (fundamental frequency of a test sine stays within ±2% of input while duration scales by `1/rate`).
- Live smoke test playing an audio clip with `rate = 1.5` on Linux and on the Android emulator.

**Done when:**
- `cargo test -p rune-media`, `cargo check --target aarch64-linux-android -p rune-media`, and `cargo check-wasm` pass; `Player::audio` works with custom HTTP headers and pitch-preserving speed on Linux and Android.

---

### S4 — Android Keystore credentials, public permissions, and Share sheet (`crates/rune`, `crates/rune/android`)

**Current behavior:**
- `crates/rune/src/credentials.rs:263` returns `CredentialError::Unsupported` on Android.
- `crates/rune/src/platform/android/permissions.rs` wraps `RunePermissions.kt` cleanly, but is `pub(crate)` and only wired to `RECORD_AUDIO` and `POST_NOTIFICATIONS`.
- Rune has no cross-platform Share API (`Intent.ACTION_SEND` on Android, `navigator.share` on Web).
- Downstream Android apps needing extra Kotlin glue have no documented extension hook on `RuneActivity`/`RuneView` in `scripts/android_app.py`.

**Change:**
- **Android `Credentials::system()`:** Add `RuneCredentials.kt` (AndroidX-free, using `android.security.keystore.KeyGenParameterSpec` + AES-GCM `Cipher` storing encrypted blobs in app-private `SharedPreferences`) and `crates/rune/src/credentials/android.rs` via JNI. Keep `Credentials::system()` headless-safe (in-memory under tests/`--snap`).
- **Public Android permissions API:** Expose a small typed API under `rune::android::permissions` (`PermissionStatus`, `query`, `request`) over the existing `RunePermissions` queue without breaking `Recorder` or `rune_notify`.
- **Cross-platform Share sheet (`Tx::share_text` / `rune::share`):**
  - Android: `Intent.ACTION_SEND` + `Intent.createChooser` via `RuneView`/`RuneActivity`.
  - Web: `navigator.share` with graceful `ShareResult::Unsupported` fallback.
  - Desktop: `ShareResult::Unsupported` (or clipboard fallback only if explicitly requested by caller; never silently pretend share succeeded).
- **Android Kotlin extension seam:** Allow `rune android build` / `scripts/android_app.py` to compile an optional app-local `android/src/` Kotlin directory alongside `dev.rune.*` (still Gradle-free and AndroidX-free) so apps can host custom Android services when needed.

**Non-goals:**
- Do not add AndroidX or Gradle dependencies to `crates/rune/android`.

**Verification:**
- Rust unit tests for credential framing/validation, permission status mapping, and share argument validation.
- Live Android emulator verification via `examples/android-gallery` (write/read/delete credential across restart, trigger Share chooser, verify `scripts/check_android_so.py` passes).

**Done when:**
- `cargo test -p rune`, `cargo check --target aarch64-linux-android -p rune`, `cargo check-wasm`, and Android APK build + emulator proof pass.

---

## Wave 2 — Navigation, Mobile Shell, Background Media, and DX (depends on Wave 1)

### S5 — `Navigator`, route stacks, and Android predictive-back animation (`crates/rune-kit`, `crates/rune`, resolves `B-0002`)

**Depends on:** S1.

**Current behavior:**
- Neither `rune` nor `rune-kit` has a route stack or declarative navigator; apps manually match enums or call `open_window`.
- `crates/rune/src/platform/android/back.rs` tracks `State::Tracking { progress }`, but the top page does not visually follow the finger (`.project/backlog/B-0002-android-predictive-back-page-animation.md`).

**Change:**
- Add `Navigator` / `NavStack<R>` in `crates/rune-kit`:
  - Explicit state machine (`rune::machine`) managing route stack, tab-preserving nested stacks, push/pop spring transitions, and interactive back-swipe progress.
  - Binds automatically to `El::on_escape` / Android Back and optionally syncs with `App::same_tab_router` on Web.
  - Supports shared-element handoffs via `El::matched`.
- Close `B-0002`: deliver Android predictive-back `progress` and swipe edge into `Runtime` / `PageStack` as a `Live<f32>` (zero view rebuilds per drag frame) so both stacked Android windows and `Navigator` routes follow the finger and spring back on cancel.

**Verification:**
- Headless unit tests for push/pop/replace/tab-switch state transitions, Back/Escape interception, and web URL sync.
- `scripts/motion-audit` scenario covering push, pop, and cancelled predictive-back swipe (zero pops/jumps/scroll-commits).
- Live Android emulator check of predictive Back gesture; delete `B-0002` + its pointer in `crates/rune/src/platform/android/BACKLOG.md` with trailers when merged.

---

### S6 — Adaptive `Scaffold`, draggable `BottomSheet`, and mobile widgets (`crates/rune-kit`)

**Depends on:** S1, S2, S5.

**Current behavior:**
- `crates/rune-kit/src/shell/` only offers desktop `SplitView`, `Sidebar`, `Toolbar`, `TabStrip`, `Page`.
- `Dialog::bottom_aligned()` is a static bottom panel with no drag handle, snap detents, or scroll-handover.
- Common mobile/consumer components (`NavigationBar`, `TopAppBar`, `ListTile`, `Avatar`, `Chip`, `FloatingActionButton`, `SwipeAction`, `PullToRefresh`, `EmptyState`) are missing.

**Change:**
- `Scaffold`: adaptive root shell reading `Cx::window_size()` + `Cx::touch_controls()` + `Cx::safe_area()` + `Cx::keyboard_inset()`:
  - Compact width (`< 720 pt` configurable): `TopAppBar` + body + optional persistent bottom bar (e.g. mini-player) + bottom `NavigationBar` + optional `FloatingActionButton`.
  - Expanded width: desktop `SplitView` / `Sidebar` + `Toolbar` + main pane + optional persistent bottom bar / inspector.
- `BottomSheet`: modal or persistent draggable sheet using `El::claims_drag_axis(false)` + `Spring` snap detents (collapsed / half / full), velocity fling dismiss, scrim fade bound to `Live<f32>` progress, and smooth scroll handover at scroll top. Mounted via S1's overlay host.
- Mobile/consumer widgets: `ListTile`, `Avatar`, `Chip`, `FloatingActionButton`, `SwipeAction` (leading/trailing reveal actions with spring settle), `PullToRefresh`, `EmptyState`.

**Verification:**
- Headless integration tests across phone (`390×844`, touch), tablet (`820×1180`), and desktop (`1280×800`) viewports, plus `motion-audit` scenarios for `BottomSheet` drag/snap/dismiss and `SwipeAction` settle.
- Add an interactive mobile-shell demo screen in `examples/android-gallery` and verify visually on the Android emulator via `headless-display` + `grim`.

---

### S7 — Android background audio: `AudioFocus`, `MediaSession`, `ForegroundService` (`crates/rune-media`, `crates/rune/android`)

**Depends on:** S3, S4.

**Current behavior:**
- Audio plays only while the app process happens to stay alive in memory; there is no `AudioFocus` (plays over calls, ignores headphone unplug), no lockscreen/notification `MediaSession` controls, and no `ForegroundService` (`FOREGROUND_SERVICE_MEDIA_PLAYBACK`).

**Change:**
- Add a clean `MediaControls` / `MediaSession` seam in `crates/rune-media` (explicit state machine for metadata, playback state, seek position, and incoming OS actions: play, pause, toggle, next, prev, skip ±N sec, seek):
  - **Android:** AndroidX-free Kotlin host (`RuneMediaService.kt` + `android.media.session.MediaSession` + `Notification.MediaStyle` + `AudioManager.requestAudioFocus` + `ACTION_AUDIO_BECOMING_NOISY` receiver + `FOREGROUND_SERVICE_MEDIA_PLAYBACK`).
  - **Linux Desktop:** MPRIS2 over D-Bus (behind existing `dbus` feature) so desktop media keys and notification trays control OpenAudible too.
  - **Web:** `navigator.mediaSession` (`MediaMetadata` + action handlers).
- Wire manifest generation in `scripts/android_app.py` (`--media-playback` or automatic opt-in) for `FOREGROUND_SERVICE` / `FOREGROUND_SERVICE_MEDIA_PLAYBACK` and the service entry.

**Verification:**
- Pure-Rust state-machine unit tests for focus loss/duck/transient-pause and session command dispatch.
- Live Android emulator test: play audio, background the app, inspect notification shade / `adb shell dumpsys media_session`, verify pause/skip actions reach Rust and audio survives screen-off.

---

### S8 — Public `rune::test` harness, `rune dev` mobile preview, and CLI unification (`crates/rune`, `crates/rune-cli`)

**Depends on:** S1, S4.

**Current behavior:**
- Headless test helpers live inside `crates/rune/tests/support/mod.rs` and `crates/rune-kit/src/headless/` rather than a public app-testing API; there is no built-in PNG golden helper or automated a11y guideline checker (min 44 dp touch targets, missing labels).
- `rune dev` runs only at desktop defaults with no phone-viewport / touch / safe-area / soft-keyboard simulation.
- `rune-cli` has `new`, `dev`, `check`, `doctor`, `android`, while web builds (`scripts/web-build.sh`) and app perf auditing (`scripts/app-audit`) are separate repo-only scripts.

**Change:**
- **Public `rune::test` module** (behind a clean opt-in or always-compiled lightweight helper): `TestApp<S>` wrapping `Runtime<S>` with `find_key`, `find_text`, `find_role`, `tap`, `drag`, `type_text`, `press_back`, `settle`, `assert_a11y_guidelines` (checks interactive names + touch-target size when in touch mode), and `assert_golden_png` (`RUNE_BLESS=1` to update).
- **Mobile preview flags** (`--mobile [phone|tablet]`, `--touch`, `--safe-area T,R,B,L`, `--keyboard H` in Rune tooling + `rune dev --mobile`): lets developers iterate on Android/mobile layouts at desktop speed with `PrimaryPointer::Touch`, simulated notch/home-indicator safe areas, and a hotkey to toggle a simulated soft keyboard.
- **CLI unification:** Add `rune web {build,dev}` and `rune audit` to `crates/rune-cli`, and add `rune new --mobile` (or extend `--android`) to scaffold a desktop + Android + Web starter using `Scaffold`.

**Verification:**
- Unit & CLI parser tests in `crates/rune-cli` and `crates/rune`.
- Run `rune new --path . /tmp/opencode/smoke-app --android` and verify `rune check`, `rune audit`, `rune dev --mobile`, `rune web build`, and `rune android build` all succeed cleanly.

---

## Later phases (sparse)

- **Phase 2 — OpenAudible (external repo, Audiobookshelf client):** Android + Desktop + Web; library grid, chapters, bookmarks, offline downloads, 0.5x–3.0x speed, sleep timer, lockscreen/MPRIS/MediaSession controls, mini-player ↔ draggable Now Playing sheet. Validate head-to-head against Flutter on cold start, 120 Hz frame p95, idle CPU/RSS, APK size, and `motion-audit`.
- **Phase 3 — Long-note `TextEdit` optimization + OpenNotes (external repo):** Per-paragraph layout in `rune-edit` (`research/27-long-note-editing.md`) + OpenNotes (Markdown/rich notes, folder/tag navigation, search, swipe actions, pull-to-refresh, Share sheet, offline persistence) on Android + Desktop + Web.
- **Phase 4 — Docs & Rune Book:** Refresh `site/` status, write the progressive Rune Book & cookbook from OpenAudible and OpenNotes patterns, publish searchable rustdoc + interactive component catalog with copyable snippets.
