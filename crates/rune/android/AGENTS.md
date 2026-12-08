# AGENTS.md — rune/android

Kotlin host (`dev.rune.*`) driving `rune::embed::LayerHost` over `ANativeWindow` + `Choreographer` via JNI.

## Layout
- `src/main/java/dev/rune/RuneActivity.kt`: full-screen edge-to-edge `Activity`, Back -> `Key::Escape`, document/photo picker launcher and camera activity result forwarding.
- `src/main/java/dev/rune/RuneView.kt`: `SurfaceView` + `Choreographer.FrameCallback`, JNI native method table, insets, touch, IME, accessibility provider.
- `src/main/java/dev/rune/RuneInputConnection.kt`: custom `InputConnection` for IME/autocorrect/surrounding text.
- `src/main/java/dev/rune/RuneSelectionOverlay.kt`: native selection handles, magnifier, floating `ActionMode` toolbar.
- `src/main/java/dev/rune/RuneClipboard.kt`, `RuneClipboardProvider.kt`: clipboard text/HTML/sensitive/image copy & paste.
- `src/main/java/dev/rune/RuneCapture.kt`, `RuneCaptureProvider.kt`: delegated system camera and temporary, write-granted JPEG URI. Keep the provider authority in the AAR manifest and `scripts/android_app.py` aligned.
- `src/main/java/dev/rune/RuneShare.kt` stages read-only share attachments in the cache and parses send intents. `RuneCaptureProvider` serves attachments under its separate `share` path; never allow writes there.
- `src/main/java/dev/rune/RuneAuthSession.kt` launches a Custom Tab or browser and watches activity pause/resume. Keep the Custom Tabs package-visibility query in the AAR manifest and `scripts/android_app.py` aligned.
- `src/main/java/dev/rune/RuneFolders.kt` queries Android document trees. Keep provider I/O off the UI thread except taking the picker grant.
- `src/main/java/dev/rune/RuneJobService.kt` runs periodic jobs without a window. `--background-jobs` declares the service and sets the Rust library metadata for cold starts.
- `src/main/java/dev/rune/RuneLocation.kt`: foreground location fixes via `LocationManager`. Request precise and approximate permissions together on Android 12+ through `RunePermissions`.
- `src/main/java/dev/rune/RuneConnectivity.kt`, `RuneBiometrics.kt`, `RuneSystemUi.kt`: default-network monitoring, framework authentication, and activity settings/display controls. JNI signatures live in `crates/rune/src/platform/android/system_api.rs`; result mappings live in the `connectivity` and `biometrics` Rust modules.
- `build.gradle.kts`, `settings.gradle.kts`, `src/main/AndroidManifest.xml`: optional AAR build of the same Kotlin sources; see `ANDROID.md` for consumption. Keep native callbacks and their classes in `consumer-rules.pro` so JNI survives shrinking.
- `src/main/java/dev/rune/RuneNotify.kt`: channels, runtime permission and click intents; JNI signatures in `crates/rune-notify/src/android.rs`.
- `src/main/java/dev/rune/RunePermissions.kt`: multiplexed runtime permission requests for `RuneActivity`, bound by `crates/rune/src/platform/android/permissions.rs` (`rune::android::permissions`).
- `src/main/java/dev/rune/RuneCredentials.kt`: Android Keystore (AES-256-GCM) + app-private `SharedPreferences` credential store backing `rune::credentials::Credentials::system()` (`crates/rune/src/credentials/android.rs`).
- `src/main/java/dev/rune/RuneMediaService.kt`: AndroidX-free `MediaSession`, `Notification.MediaStyle` foreground service (`FOREGROUND_SERVICE_MEDIA_PLAYBACK`), `AudioManager` focus manager, and `ACTION_AUDIO_BECOMING_NOISY` receiver backing `rune::MediaControls` (`crates/rune-media/src/session/android.rs`).

## Invariants & cross-updates
- Keep `dev.rune.*` free of AndroidX dependencies so Gradle-less builds (`scripts/android-app`) keep working.
- Change any `external fun native*` signature -> update matching `RegisterNatives` entry in `crates/rune/src/platform/android/host/jni.rs` (or the owning bridge, such as `bridge/device_requests.rs` for camera and location).
- Keep `ANDROID.md` updated when adding manifest requirements, meta-data keys, or embedding hooks.
