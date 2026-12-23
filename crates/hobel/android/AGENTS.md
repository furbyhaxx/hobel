# AGENTS.md — hobel/android

Kotlin host (`dev.hobel.*`) driving `hobel::embed::LayerHost` over `ANativeWindow` + `Choreographer` via JNI.

## Layout
- `src/main/java/dev/hobel/HobelActivity.kt`: full-screen edge-to-edge `Activity`, Back -> `Key::Escape` marked by `Tx::key_from_back`, document/photo picker launcher and camera activity result forwarding.
- `src/main/java/dev/hobel/HobelView.kt`: `SurfaceView` + `Choreographer.FrameCallback`, JNI native method table, insets, touch, IME, accessibility provider.
- `src/main/java/dev/hobel/HobelInputConnection.kt`: custom `InputConnection` for IME/autocorrect/surrounding text.
- `src/main/java/dev/hobel/HobelSelectionOverlay.kt`: native selection handles, magnifier, floating `ActionMode` toolbar.
- `src/main/java/dev/hobel/HobelClipboard.kt`, `HobelClipboardProvider.kt`: clipboard text/HTML/sensitive/image copy & paste.
- `src/main/java/dev/hobel/HobelCapture.kt`, `HobelCaptureProvider.kt`: delegated system camera and temporary, write-granted JPEG URI. Keep the provider authority in the AAR manifest and `scripts/android_app.py` aligned.
- `src/main/java/dev/hobel/HobelShare.kt` stages read-only share attachments in the cache and parses send intents. `HobelCaptureProvider` serves attachments under its separate `share` path; never allow writes there.
- `src/main/java/dev/hobel/HobelAuthSession.kt` launches a Custom Tab or browser and watches activity pause/resume. Keep the Custom Tabs package-visibility query in the AAR manifest and `scripts/android_app.py` aligned.
- `src/main/java/dev/hobel/HobelFolders.kt` queries Android document trees. Keep provider I/O off the UI thread except taking the picker grant.
- `src/main/java/dev/hobel/HobelJobService.kt` runs periodic jobs without a window. `--background-jobs` declares the service and sets the Rust library metadata for cold starts.
- `src/main/java/dev/hobel/HobelLocation.kt`: foreground location fixes via `LocationManager`. Request precise and approximate permissions together on Android 12+ through `HobelPermissions`.
- `src/main/java/dev/hobel/HobelConnectivity.kt`, `HobelBiometrics.kt`, `HobelSystemUi.kt`: default-network monitoring, framework authentication, and activity settings/display controls. JNI signatures live in `crates/hobel/src/platform/android/system_api.rs`; result mappings live in the `connectivity` and `biometrics` Rust modules.
- `build.gradle.kts`, `settings.gradle.kts`, `src/main/AndroidManifest.xml`: optional AAR build of the same Kotlin sources; see `ANDROID.md` for consumption. Keep native callbacks and their classes in `consumer-rules.pro` so JNI survives shrinking.
- `src/main/java/dev/hobel/HobelNotify.kt`: channels, runtime permission and click intents; JNI signatures in `crates/hobel-notify/src/android.rs`.
- `src/main/java/dev/hobel/HobelPermissions.kt`: multiplexed runtime permission requests for `HobelActivity`, bound by `crates/hobel/src/platform/android/permissions.rs` (`hobel::android::permissions`).
- `src/main/java/dev/hobel/HobelCredentials.kt`: Android Keystore (AES-256-GCM) + app-private `SharedPreferences` credential store backing `hobel::credentials::Credentials::system()` (`crates/hobel/src/credentials/android.rs`).
- `src/main/java/dev/hobel/HobelMediaService.kt`: AndroidX-free `MediaSession`, `Notification.MediaStyle` foreground service (`FOREGROUND_SERVICE_MEDIA_PLAYBACK`), `AudioManager` focus requests, and `ACTION_AUDIO_BECOMING_NOISY` receiver backing `hobel::MediaControls` (`crates/hobel-media/src/session/android.rs`). Audio focus lives in the companion and outlives the service.
- `src/main/java/dev/hobel/HobelAudioFocus.kt`: holds the one focus request and ties each reply and focus change to its attempt. It has no service or `Context` dependency, so `HobelAudioFocusTests` drives it with a fake manager.

## Invariants & cross-updates
- Keep `dev.hobel.*` free of AndroidX dependencies so Gradle-less builds (`scripts/android-app`) keep working.
- Change any `external fun native*` signature -> update matching `RegisterNatives` entry in `crates/hobel/src/platform/android/host/jni.rs` (or the owning bridge, such as `bridge/device_requests.rs` for camera and location).
- Keep `ANDROID.md` updated when adding manifest requirements, meta-data keys, or embedding hooks.
