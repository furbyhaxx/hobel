# AGENTS.md — rune/android

Kotlin host (`dev.rune.*`) driving `rune::embed::LayerHost` over `ANativeWindow` + `Choreographer` via JNI.

## Layout
- `src/main/java/dev/rune/RuneActivity.kt`: full-screen edge-to-edge `Activity`, Back -> `Key::Escape`, SAF document picker launcher.
- `src/main/java/dev/rune/RuneView.kt`: `SurfaceView` + `Choreographer.FrameCallback`, JNI native method table, insets, touch, IME, accessibility provider.
- `src/main/java/dev/rune/RuneInputConnection.kt`: custom `InputConnection` for IME/autocorrect/surrounding text.
- `src/main/java/dev/rune/RuneSelectionOverlay.kt`: native selection handles, magnifier, floating `ActionMode` toolbar.
- `src/main/java/dev/rune/RuneClipboard.kt`, `RuneClipboardProvider.kt`: clipboard text/HTML/sensitive/image copy & paste.
- `src/main/java/dev/rune/RunePermissions.kt`: multiplexed runtime permission requests for `RuneActivity`, bound by `crates/rune/src/platform/android/permissions.rs`.

## Invariants & cross-updates
- Keep `dev.rune.*` free of AndroidX dependencies so Gradle-less `kotlinc` + `d8` + `aapt2` builds (`scripts/android-run.sh`) keep working.
- Change any `external fun native*` signature in `RuneView.kt` or `RuneClipboard.kt` -> update matching `RegisterNatives` entry in `crates/rune/src/platform/android/host/jni.rs` (or `a11y.rs` / `input.rs` / `selection_jni.rs` / `bridge.rs`).
- Keep `ANDROID.md` updated when adding manifest requirements, meta-data keys, or embedding hooks.
