# Hobel Android Capabilities & Native Bridges

Read this reference when using Hobel's built-in Android OS APIs, permissions, media, storage, alarms, home widgets, or background jobs.

Hobel's Android host (`dev.hobel.HobelActivity` + `dev.hobel.HobelView`) is **AndroidX-free** and **Google-Play-Services-free**. Declare capabilities once in `Hobel.toml` under `[app.capabilities]` (or CLI flags on `scripts/android-app`) so the packager merges permissions, providers, services, and XML metadata automatically.

## Built-in Android APIs

| Capability | Rust API | `Hobel.toml` / setup | Notes |
| --- | --- | --- | --- |
| **File / photo / folder pickers (SAF)** | `Tx::pick_file`, `pick_files`, `pick_photos`, `pick_save_file`, `pick_folder` | None required | Uses Android 13+ Photo Picker / SAF with detached POSIX FDs (`FileHandle`, zero cache copy). Path-based `open_file`/`save_file` fail on Android — always use handle-based `pick_*`. |
| **Camera (photo & live stream)** | `Tx::capture_photo`, `hobel_media::CameraStream` | None for system camera intent; `CAMERA` if declared / for `CameraStream` | `capture_photo` returns a temporary `FileHandle`; `CameraStream` uses Camera2 NDK (`libcamera2ndk.so`). |
| **Audio playback, recording & MediaSession** | `hobel_media::AudioOutput`, `Recorder`, `hobel::MediaControls` | `microphone = true`, `media_playback = true` | AAudio playback/recording (`.m4a`/`.wav`); `MediaControls` registers `HobelMediaService` (`mediaPlayback` foreground service) with lock-screen controls. |
| **Video playback & thumbnails** | `hobel_media::Player`, `Thumbnails`, `.video(&player, SurfaceFit::Fit)` | `INTERNET` permission for remote HTTP(S) | Uses NDK `AMediaExtractor`/`AMediaCodec` with CPU-backed surface upload (no custom HTTP headers). Videos start muted (`player.set_muted(false)`). |
| **Clipboard (text, HTML, secrets, images)** | `Tx::copy`, `Tx::copy_image`, `hobel::clipboard` | `HobelClipboardProvider` auto-added by packager | Supports `EXTRA_IS_SENSITIVE`, change revision, image paste via `ContentResolver`, and image copy via unexported provider. |
| **Share out & share target** | `Tx::share`, `Tx::share_then`, `App::on_receive_share` | `share_targets = ["text/plain", "image/*"]` | Read incoming `FileHandle`s on a worker and copy if needed past the temporary URI grant. `FileHandle::name` is the sender's file name with slashes and control characters replaced. |
| **Deep links, App Links & OAuth** | `Tx::open_url`, `App::on_open_url`, `Tx::open_auth_session` | `schemes = ["myapp"]` | `open_auth_session` uses Chrome Custom Tabs or default browser; app owns PKCE & OAuth `state` validation. Treat all incoming URLs as untrusted input. |
| **Notifications (local)** | `hobel_notify::{on_click, request_permission, post}` | `android_permissions = ["POST_NOTIFICATIONS"]` (API 33+) | Silent by default; `.sound(true)` uses sound channel. Call `on_click` at launch; request permission only on user action. |
| **Secure credentials & sandbox dirs** | `hobel::credentials::Credentials::system()`, `hobel::dirs::AppDirs`, `hobel::Prefs` | None | Keystore AES-256-GCM + app-private `SharedPreferences`. Always call `Credentials` off the UI thread. |
| **Biometrics, connectivity & location** | `Tx::authenticate_biometrics`, `hobel::connectivity::{current, subscribe}`, `Tx::request_location` | `biometrics = true`, `connectivity = true`, `location = true` | Uses framework `BiometricPrompt`, `ConnectivityManager`, and `LocationManager` (no Play Services). |
| **Runtime permissions & display** | `hobel::android::permissions::{query, request}`, `Tx::open_app_settings`, `App::keep_awake`, `Tx::set_screen_orientation`, `Tx::set_system_bars`, `Tx::set_system_bars_appearance` | Declare requested permissions in `Hobel.toml` / manifest | FIFO-queued permission requests shared with `Recorder` and `hobel-notify`. |
| **App shortcuts** | `hobel::app_shortcuts::{publish, update, disable, enable, request_pin, pinned, report_used}` | `[[build.android.shortcuts]]` | Static manifest shortcuts + dynamic/pinned `ShortcutManager` actions using opaque IDs and validated `VIEW` routes. |
| **Home screen widgets** | `hobel::home_widgets::{publish, publish_instance, clear, clear_instance, instances, request_pin}` | `[[build.android.widgets]]` | `RemoteViews` cards (<= 16 KiB JSON); resizes load snapshots without starting Rust. |
| **Alarms & reminders** | `hobel::alarms::{arm, schedule, list, set_enabled, cancel, snooze, dismiss, exact_access, full_screen_access}` | `alarms`, `exact_alarms`, `alarm_clock`, `full_screen_alarms` | Direct Boot `AlarmManager.setAlarmClock` + foreground ringing service + lock-screen Activity; snooze/dismiss by `Entry.occurrence` token, never definition ID. |
| **Periodic background jobs** | `hobel::background::{on_run, schedule, cancel}` | `background_jobs = true` | Register `background::on_run` inside `android_main!` *before* starting UI — `HobelJobService` can cold-start Rust with no Activity. Minimum interval 15 min. |
| **Foldable hinge & posture** | `Cx::display_features`, `Cx::fold_posture`, `DisplayFeature`, `FoldPosture` | `<uses-library android:name="androidx.window.extensions" android:required="false"/>` (auto-added) | Reflection-based Window Extensions bridge (AndroidX-free); reports hinge rect in logical dp, orientation, separation, and `Flat`/`HalfOpened` posture live on resize/config change. |
| **System spellcheck** | `hobel_spell` (`preferred`, `check`, `suggest`, `learn`) + floating toolbar | None required | Uses `TextServicesManager` / `SpellCheckerSession` off the UI thread, surfacing replacements and Learn Spelling in the floating toolbar; falls back to `hobel_spell::registered` Hunspell dictionaries when unavailable. |
| **Remote push (UnifiedPush / optional FCM)** | `hobel_notify::push::{register_unified_push, unregister_unified_push}` | `HobelUnifiedPush.kt` receiver (or optional `templates/HobelFirebaseMessagingService.kt`) | Play-Services-free UnifiedPush broadcast bridge; optional Firebase template forwards tokens and data payloads into the same Rust JNI seam. |
| **Material You dynamic palette (API 31+)** | `Cx::dynamic_palette`, `Cx::dynamic_palette_for_appearance`, `PaletteSeed::from_dynamic_palette`, `Kit::from_dynamic_palette`, `Kit::dynamic_for_cx` | None required | Reads Android 12+ `system_accent1/2/3` and `system_neutral1/2` tones; returns `None` on Android < 12 and non-Android platforms. Preserves WCAG contrast and `forced-colors` precedence. |
| **Wide-gamut Display P3 surfaces (API 26+)** | `App::wide_color(true)` | None required | Enables `COLOR_MODE_WIDE_COLOR_GAMUT` and Vulkan `Rgba16Float` + Display P3 conversion on supported displays; falls back cleanly to sRGB when unsupported. |
| **Stylus pressure, tilt & orientation** | `TouchTool`, `TouchSample`, `PointerEvent::touch`, `Drag::touch` | None required | Forwards Android `MotionEvent` tool type (finger/stylus/eraser/mouse), pressure, tilt, and orientation (including historical batches) with 4 pt pen gesture slop. Single-finger slop uses `ViewConfiguration.scaledTouchSlop` in logical points at contact start (8 pt fallback). Touch double taps use `ViewConfiguration.getDoubleTapTimeout()` independently of mouse timing. |
| **IME rich content (`commitContent`)** | `El::on_ime_content`, `ImeContent`, `TestApp::commit_ime_content` | None required | Advertises accepted MIME types on `EditorInfo.contentMimeTypes`, reads attachments off the UI thread (8 MiB cap), and releases URI grants cleanly. |
| **Hardware keyboard presence** | `Cx::has_hardware_keyboard`, `Runtime::set_has_hardware_keyboard`, `TestApp::set_has_hardware_keyboard` | `keyboard\|keyboardHidden` in `configChanges` (auto-added) | Tracked live via Android `Configuration` + `InputManager.InputDeviceListener`, iOS `GCKeyboard`, desktop default, and web pointer/key heuristics. |

## System bar icons

Use `Tx::set_system_bars_appearance(SystemBarsAppearance::both(SystemBarIcons::Light))` for white icons over a dark background. `Dark` requests dark icons over a light surface (Android calls this the light-appearance flag). For different backgrounds use `SystemBarsAppearance::new(status, navigation)`. Restore `SystemBarsAppearance::AUTO` to follow the OS. Set the policy when the theme changes, independently of bar visibility. It survives rotation, immersive mode and activity recreation. A recreated activity restarts the app at its first page with the old policy still applied, so set the policy for that page from `App::on_ready`. Only Android applies it to native bars; desktop, iOS and web record the request. The gallery's System bar icons page shows every combination over light, dark and split surfaces.

## Media focus and interruption

Handle `MediaControls::take_actions()` on a player thread, woken by the waker passed to `set_waker`: Android stops the UI loop while the app is hidden or the screen is off, so actions handled in `poll` wait until the app returns. Call `MediaControls::request_focus()` before starting local output. Start only if `has_focus()` is true. Android posts the request and wakes the session with `MediaAction::FocusGained` or `FocusLost`; other backends grant immediately. Keep the pending play intent with its original source. On gain start only if the request still applies. On denial stay paused and let the user retry. Abandon focus on source cancellation and stop the session on teardown. `focus_state()` reports `Pending` until the answer arrives; a second request while pending is ignored, and a focus change that arrives before the answer never counts as a grant.

Acknowledge a transient focus pause with `set_playback(MediaPlaybackStatus::Paused, position, rate)`. The session sends Play on gain if playback was interrupted. For a manual pause call `cancel_resume()` too, and also when the user opens another item during the interruption. A route disconnect, stop or permanent loss cancels resume. A repeated transient loss sends nothing new, and gain sends Play once. Publish the playback position on transport changes. Updating only artwork, chapter metadata or skip intervals preserves the Android clock anchor.

Only the newest `MediaControls` drives the Android session: creating another one abandons the older one's focus and ignores what it publishes afterwards. Focus stays held while Android stops the paused notification service in the background. See the Media session page in `examples/android-gallery` for the whole flow.

## Haptics, input, and Wear OS

- Call `tx.haptic(Haptic::Selection | Impact(..) | Notify(..))` for tactile confirmation (uses `View.performHapticFeedback`, needs no `VIBRATE` permission).
- Set `El::input_mode(InputMode::Email | Url | Search | Numeric | Decimal | Tel | Text)` and `.single_line()` / `.secure()` for appropriate soft keyboards and IME actions.
- Check `cx.is_round_screen()` on Wear OS and wrap content in `WearScaffold` (rotary crown `SOURCE_ROTARY_ENCODER` scroll events route automatically).
- Add custom Kotlin helpers under `<crate>/android/src/` (or `build.android.kotlin_src` in `Hobel.toml`) — `hobel build` compiles them alongside `dev.hobel.*` with zero Gradle setup.

### Dependency packaging

Android builds and runs merge `[package.metadata.hobel.android]` from
Cargo dependencies. Use `permissions`, `deny_permissions`, `min_sdk`,
`kotlin_src` directories and fixed `gradle` coordinates. Gradle must be
on PATH for JVM JAR resolution. AAR resources need an Android Gradle app.
Conflicting permissions or an explicitly inadequate minimum SDK fail packaging.
Bundled files are indexed in `assets/hob-assets/manifest.json`.
Set `[build.android].abis` to one ABI for architecture-specific metadata
when running on a device. Automatic device selection considers both ABIs.
