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
| **Share out & share target** | `Tx::share`, `Tx::share_then`, `App::on_receive_share` | `share_targets = ["text/plain", "image/*"]` | Read incoming `FileHandle`s on a worker and copy if needed past the temporary URI grant. |
| **Deep links, App Links & OAuth** | `Tx::open_url`, `App::on_open_url`, `Tx::open_auth_session` | `schemes = ["myapp"]` | `open_auth_session` uses Chrome Custom Tabs or default browser; app owns PKCE & OAuth `state` validation. Treat all incoming URLs as untrusted input. |
| **Notifications (local)** | `hobel_notify::{on_click, request_permission, post}` | `android_permissions = ["POST_NOTIFICATIONS"]` (API 33+) | Silent by default; `.sound(true)` uses sound channel. Call `on_click` at launch; request permission only on user action. |
| **Secure credentials & sandbox dirs** | `hobel::credentials::Credentials::system()`, `hobel::dirs::AppDirs`, `hobel::Prefs` | None | Keystore AES-256-GCM + app-private `SharedPreferences`. Always call `Credentials` off the UI thread. |
| **Biometrics, connectivity & location** | `Tx::authenticate_biometrics`, `hobel::connectivity::{current, subscribe}`, `Tx::request_location` | `biometrics = true`, `connectivity = true`, `location = true` | Uses framework `BiometricPrompt`, `ConnectivityManager`, and `LocationManager` (no Play Services). |
| **Runtime permissions & display** | `hobel::android::permissions::{query, request}`, `Tx::open_app_settings`, `App::keep_awake`, `Tx::set_screen_orientation`, `Tx::set_system_bars` | Declare requested permissions in `Hobel.toml` / manifest | FIFO-queued permission requests shared with `Recorder` and `hobel-notify`. |
| **App shortcuts** | `hobel::app_shortcuts::{publish, update, disable, enable, request_pin, pinned, report_used}` | `[[build.android.shortcuts]]` | Static manifest shortcuts + dynamic/pinned `ShortcutManager` actions using opaque IDs and validated `VIEW` routes. |
| **Home screen widgets** | `hobel::home_widgets::{publish, publish_instance, clear, clear_instance, instances, request_pin}` | `[[build.android.widgets]]` | `RemoteViews` cards (<= 16 KiB JSON); resizes load snapshots without starting Rust. |
| **Alarms & reminders** | `hobel::alarms::{arm, schedule, list, set_enabled, cancel, snooze, dismiss, exact_access, full_screen_access}` | `alarms`, `exact_alarms`, `alarm_clock`, `full_screen_alarms` | Direct Boot `AlarmManager.setAlarmClock` + foreground ringing service + lock-screen Activity; snooze/dismiss by `Entry.occurrence` token, never definition ID. |
| **Periodic background jobs** | `hobel::background::{on_run, schedule, cancel}` | `background_jobs = true` | Register `background::on_run` inside `android_main!` *before* starting UI — `HobelJobService` can cold-start Rust with no Activity. Minimum interval 15 min. |
| **Foldable hinge & posture** | `Cx::display_features`, `Cx::fold_posture`, `DisplayFeature`, `FoldPosture` | `<uses-library android:name="androidx.window.extensions" android:required="false"/>` (auto-added) | Reflection-based Window Extensions bridge (AndroidX-free); reports hinge rect in logical dp, orientation, separation, and `Flat`/`HalfOpened` posture live on resize/config change. |
| **System spellcheck** | `hobel_spell` (`preferred`, `check`, `suggest`, `learn`) + floating toolbar | None required | Uses `TextServicesManager` / `SpellCheckerSession` off the UI thread, surfacing replacements and Learn Spelling in the floating toolbar; falls back to `hobel_spell::registered` Hunspell dictionaries when unavailable. |

## Haptics, input, and Wear OS

- Call `tx.haptic(Haptic::Selection | Impact(..) | Notify(..))` for tactile confirmation (uses `View.performHapticFeedback`, needs no `VIBRATE` permission).
- Set `El::input_mode(InputMode::Email | Url | Search | Numeric | Decimal | Tel | Text)` and `.single_line()` / `.secure()` for appropriate soft keyboards and IME actions.
- Check `cx.is_round_screen()` on Wear OS and wrap content in `WearScaffold` (rotary crown `SOURCE_ROTARY_ENCODER` scroll events route automatically).
- Add custom Kotlin helpers under `<crate>/android/src/` (or `build.android.kotlin_src` in `Hobel.toml`) — `hobel build` compiles them alongside `dev.hobel.*` with zero Gradle setup.
