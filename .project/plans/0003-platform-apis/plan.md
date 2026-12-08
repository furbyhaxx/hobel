---
document:
  type: "plan"
  id: "PLAN-0003"
  title: "Cross-platform native APIs (Android, Desktop, Web)"
  description: "Close high- and medium-impact platform API gaps across Android, Desktop, and Web without AndroidX or Play Services."
  status: "draft"
  revision: 1
  created_at: "2026-12-08T06:54:55+01:00"
  updated_at: "2026-12-08T06:54:55+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "initial plan covering high- and medium-impact platform APIs identified from OpenCode, OpenAudible, and OpenNotes"
      changes: ["created"]
---

## Goal

Close every high- and medium-impact platform API gap across **Android (AndroidX-free, Play-Services-free), Desktop, and Web (`wasm32`)** so real consumer apps (`opencode-rs-app`, `OpenAudible`, `OpenNotes`) do not fall back to generic file pickers or dead stubs.

Low-impact specialized hardware APIs and iOS-specific media/notification backends are tracked as open backlog items (`B-0003`, `B-0004`).

## Progress

- **Done:** none yet (plan created).
- **Now:**
  - **P0 (`feat/capture-and-location`, in flight):** Camera still capture (`rune::capture`), Android API 33+ Photo Picker (`Tx::pick_photos`), Current Location (`rune::location`).
  - **P4a (`feat/media-camera-route-spell`):** `rune-media` live camera frame stream into `NativeSurface` (Android NDK `camera2ndk` + Web `getUserMedia`), `rune-media` audio output route listing/switching, and Android `rune-spell` (`spellbook` pure-Rust Hunspell).
  - **P4b (`feat/notify-push-seam`):** `rune-notify` remote push registration / UnifiedPush + Web Push subscription seam.
- **Next (starts once P0 merges to `dev`):**
  - **P1:** Network connectivity (`rune::connectivity`: Android `ConnectivityManager`, Linux D-Bus portal/NM, Web `navigator.onLine`/`connection`).
  - **P2:** Biometrics (`rune::biometrics`), Open App Settings (`Tx::open_app_settings`), Android `keep_awake` (`FLAG_KEEP_SCREEN_ON`), and orientation lock + immersive system bars.
  - **P3:** File/image sharing (`rune::share` extension), Incoming Share target (`App::on_receive_share`), In-app Auth Browser (Android Custom Tabs intent + callback scheme / Web popup), Android Folder Picker (`ACTION_OPEN_DOCUMENT_TREE`), and Android `JobScheduler` background work seam.

---

## Wave 1 (disjoint from P0)

### P4a — Live Camera Stream, Audio Routing, and Android Spellcheck (`crates/rune-media`, `crates/rune-spell`)

**Current behavior:**
- `crates/rune-media` has `NativeSurface` and `AudioOutput`, but no live camera capture stream (`CameraStream` feeding `NativeSurface` for in-app QR scanning or camera previews) and no audio route/device listing or speaker/Bluetooth selection API.
- `crates/rune-spell` compiles to a no-op stub on Android even though `spellbook` is pure Rust.

**Change:**
- **`crates/rune-media/src/camera/`:** Cross-platform `CameraStream` (`CameraFacing`, `CameraConfig`, `CameraState`, pure `rune_core::machine` state machine) writing frames into a `NativeSurface`:
  - Android: pure NDK `libcamera2ndk` + `libmediandk` `AImageReader` (dynamically loaded via `dlopen` so older/minimal devices degrade gracefully without breaking `scripts/check_android_so.py`!), YUV→RGBA upload via `NativeSurface::push_bytes`.
  - Web (`wasm32`, `web-video`): `navigator.mediaDevices.getUserMedia` into a hidden `<video>` element + `NativeSurface` frame upload.
  - Headless / unsupported targets: clean `CameraState::Unsupported` + synthetic test frame injector for unit tests.
- **`crates/rune-media/src/audio/route/`:** `AudioRouteDevice`, `AudioRouteKind` (`Speaker`, `Earpiece`, `WiredHeadset`, `Bluetooth`, `Usb`, `Other`), `list_audio_output_devices()`, `current_audio_route()`, `select_audio_route(id)` (Android `AudioManager` via JNI / Linux PulseAudio sink enumeration / clean fallback elsewhere).
- **`crates/rune-spell`:** Enable the pure-Rust `hunspell` (`spellbook`) backend on `target_os = "android"` (allowing apps to register dictionaries from app data/bundled bytes via `rune_spell::add_dictionary` without blocking the UI thread).

**Verification:**
- `cargo test -p rune-media -p rune-spell`
- `cargo check --target aarch64-linux-android -p rune-media -p rune-spell`
- `cargo check --target wasm32-unknown-unknown -p rune-media -p rune-spell`

### P4b — Remote Push Subscription Seam (`crates/rune-notify`)

**Current behavior:**
- `crates/rune-notify` handles local notifications on Android, Linux, macOS, Windows, and Web, but has no remote push endpoint/token registration or incoming push payload callback seam.

**Change:**
- Add a clean, transport-agnostic push seam in `crates/rune-notify/src/push.rs` (`PushState`, `PushSubscription { endpoint, keys }`, `PushMessage`, `on_push_message`, `on_push_token`, `register_push_vapid(key)` / `deliver_push(...)`):
  - Web (`wasm32`): integrates with `ServiceWorkerRegistration.pushManager.subscribe` (VAPID public key) and forwards `rune-push` messages from the service worker.
  - Android / Desktop: supports UnifiedPush distributor broadcast / app-delivered push payloads (`deliver_token` / `deliver_message`) through a pure state machine so apps can wire UnifiedPush, ntfy, or FCM cleanly without pulling Google Play Services into Rune.

**Verification:**
- `cargo test -p rune-notify`
- `cargo check --target wasm32-unknown-unknown -p rune-notify`
- `cargo check --target aarch64-linux-android -p rune-notify`

---

## Wave 2 (starts after P0 merges into `dev`)

### P1 — Network Connectivity (`crates/rune`, `crates/rune/android`)
- `rune::connectivity` (`NetworkStatus`, `NetworkKind`, `current()`, `App::on_connectivity`, `Cx::network()`): Android `ConnectivityManager` + `NetworkCallback` (`RuneConnectivity.kt`), Linux D-Bus `org.freedesktop.portal.NetworkMonitor`, Web `navigator.onLine` + `online`/`offline` + `navigator.connection`.

### P2 — Biometrics, Open App Settings, Android `keep_awake`, Orientation & System Bars (`crates/rune`, `crates/rune/android`)
- `rune::biometrics`: Android framework `BiometricPrompt` (API 28+, AndroidX-free), clean `Unsupported` elsewhere.
- `Tx::open_app_settings`: Android `ACTION_APPLICATION_DETAILS_SETTINGS`, macOS/Windows system settings URLs.
- Android `keep_awake`: `FLAG_KEEP_SCREEN_ON` wired to `App::keep_awake` / `Tx::set_keep_awake`.
- `Tx::set_orientation_lock` & `Tx::set_system_bars`: Android `requestedOrientation` + `WindowInsetsController` / Web Fullscreen + Screen Orientation API.

### P3 — File Sharing, Incoming Share Target, In-App Auth Browser, Android Folder Picker, Background `JobScheduler` (`crates/rune`, `crates/rune/android`, `scripts/android_app.py`)
- Extend `rune::share` with `ShareRequest::file` / `files` (`EXTRA_STREAM` on Android, `navigator.share({ files })` on Web).
- `App::on_receive_share` + `SharedContent` for Android `ACTION_SEND` / `ACTION_SEND_MULTIPLE` (plus `--share-target` in `scripts/android_app.py`).
- `rune::auth_session`: Android Custom Tabs intent (pure extra, zero AndroidX) + callback scheme / Web popup helper.
- Android `ACTION_OPEN_DOCUMENT_TREE` folder picker (`Tx::pick_folder` / `FolderHandle`).
- Android `JobScheduler` (`RuneJobService.kt`) background sync registration seam (`rune::background`).
