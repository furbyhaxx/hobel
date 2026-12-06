# Android

Rune runs natively on Android without `winit`'s event loop at runtime: a small Kotlin host (`dev.rune.RuneActivity` and `dev.rune.RuneView`) owns an Android `SurfaceView` and `Choreographer`, and drives Rune's `LayerHost` directly over an `ANativeWindow` via JNI.

## Architecture (S1)

- **Rust host (`crates/rune/src/platform/android/`)**:
  - `machine.rs`: pure lifecycle state machine covering surface creation, resize/rotation, `surfaceDestroyed`/`surfaceCreated` trips, `onPause`/`onResume`, Choreographer scheduling deduplication, insets, dark mode, and Back navigation.
  - `host.rs`: JNI bridge bound in `JNI_OnLoad` via `RegisterNatives`, type-erasing `App<S>` into `LayerHost<S>` when `App::try_run` runs.
  - `logcat.rs`: forwards `stdout`, `stderr`, and Rust panics to Android logcat under tag `Rune`.
- **Embedded surface (`rune::embed::LayerHost`)**:
  - Accepts an `ANativeWindow *` via `LayerHost::from_native_window`.
  - Supports `LayerHost::detach_surface` and `LayerHost::attach_native_window` so the `Runtime<S>`, app state, and GPU device survive across Home/return surface destruction.
  - Uses `wgpu::Limits::downlevel_defaults()` automatically on adapters with 16 KiB uniform buffer limits (Android GLES) while supporting Vulkan and GLES.
- **Kotlin host (`crates/rune/android/src/main/java/dev/rune/`)**:
  - `RuneActivity`: full-screen edge-to-edge `Activity` requesting `Window.FEATURE_NO_TITLE` and `SOFT_INPUT_ADJUST_NOTHING`, reading the shared library name from manifest meta-data `dev.rune.lib_name`, moving task-root activities to the back on unhandled Back so state survives launcher re-entry, and launching Storage Access Framework document pickers for `RuneView`.
  - `RuneView`: `SurfaceView` + `Choreographer.FrameCallback` forwarding surface lifecycle, display density, system bars/display cutout, soft keyboard inset, dark mode, Back presses, `Intent.ACTION_VIEW` link launches, and Storage Access Framework document picks (`onDocumentPick`, `onDocumentPickActivityResult`, `deliverDocumentPick`, `openDocumentFd`).
  - `RuneClipboard` / `RuneClipboardProvider`: wraps Android's `ClipboardManager` for plain text, HTML, sensitive secrets (`ClipDescription.EXTRA_IS_SENSITIVE`), change revisions (`OnPrimaryClipChangedListener`), image paste via `ContentResolver`, and image copy via an unexported `ContentProvider`.
- **Document picker (`Tx::pick_file`, `Tx::pick_files`, `Tx::pick_save_file`)**:
  - Handle-based dialogs launch `ACTION_OPEN_DOCUMENT` (single or multi-select with filter extensions mapped to MIME types) or `ACTION_CREATE_DOCUMENT` (with the suggested file name).
  - Picked `content://` URIs are wrapped in `FileHandle::from_provider` backed by `ContentResolver.openFileDescriptor(..).detachFd()`, streaming directly through `std::fs::File` without copying into app cache.
  - Path-based dialogs (`open_file`, `open_files`, `save_file`, `open_folder`) are refused with a `FileDialogError`. Embedding hosts with their own `Activity` set `RuneView.onDocumentPick` and hand the result back via `onDocumentPickActivityResult` or `deliverDocumentPick`.
- **Insets and Back**:
  - Hardware system bars and display cutouts map to `Cx::safe_area()` (`[top, right, bottom, left]` in dp).
  - Soft keyboard overlap maps separately to `Cx::keyboard_inset()` (dp from bottom) so `El::on_edge_drag` bands stay bound to hardware chrome while views can pad by `cx.safe_area()[2].max(cx.keyboard_inset())` and focused text fields auto-scroll above the keyboard.
  - System Back always routes `Key::Escape` through a synchronous zero-dt frame and asks the runtime whether the key was consumed (`take_key_consumed`). Consumed (closing a modal/panel, blurring a focused text field, cancelling a drag, or an app `on_key` returning `true`) keeps the Activity open and schedules a redraw; unconsumed (including when a non-text control such as a button keeps focus) delegates to Android to leave the Activity.

## Prerequisites

- Rust targets:
  ```sh
  rustup target add aarch64-linux-android x86_64-linux-android
  ```
- Android SDK (`ANDROID_HOME`) with a platform (`platforms/android-*`) and build-tools (`aapt2`, `d8`, `zipalign`, `apksigner`).
- Android NDK (`ANDROID_NDK_LATEST_HOME` or `$ANDROID_HOME/ndk/*`).
- `kotlinc` and `keytool` (JDK) on `PATH`.

## Building and running `examples/android-hello`

Build a signed debug APK without Gradle:

```sh
bash scripts/android-run.sh --build-only --abi x86_64
```

Install and launch on a running emulator or connected device:

```sh
bash scripts/android-run.sh --abi x86_64       # x86_64 emulator
bash scripts/android-run.sh --abi arm64-v8a    # arm64 device or emulator
adb logcat -s Rune
```

## Writing an Android Rune app

Compile your crate as a `cdylib` and export the entry point with `rune::android_main!`:

```rust,ignore
use rune::{App, AppSpec, Cx, El, col, text};

fn view(_: &(), cx: &mut Cx<()>) -> El {
    let [top, right, bottom, left] = cx.safe_area();
    let bottom = bottom.max(cx.keyboard_inset());
    col().w_full().h_full().pt(top).pr(right).pb(bottom).pl(left).child(text("Hello"))
}

pub fn start() {
    App::new(AppSpec::new("Hello", (360.0, 800.0), || (), view)).run();
}

rune::android_main!(start);
```

Include `crates/rune/android/src/main/java` in your Android project and declare `dev.rune.RuneActivity` with `android:theme="@android:style/Theme.DeviceDefault.NoActionBar"` (avoiding a title bar on the starting window; `RuneActivity` also requests `Window.FEATURE_NO_TITLE`), `<meta-data android:name="dev.rune.lib_name" android:value="your_crate" />`, and `android:windowSoftInputMode="adjustNothing"`.

Use this Activity attribute to keep the Rust app alive across rotation, split-screen resizing, and changes to locale, density, text size, and dark mode:

```xml
android:configChanges="orientation|keyboardHidden|keyboard|screenSize|smallestScreenSize|locale|layoutDirection|fontScale|screenLayout|density|uiMode"
```

### System preferences and lifecycle

Scale your type ramp with `Cx::system_text_scale()`, or pass it to `Cx::zoom()` if the whole interface should grow. `Cx::system_dark()`, `Cx::system_reduced_motion()`, `Cx::system_increased_contrast()`, and `Cx::accent()` also update while the app is running. Rune treats the Android animator duration setting of zero as reduced motion. Accent colors come from the device's dynamic palette on Android 12 and later, or the Activity theme's `colorAccent` on older versions.

Use `App::on_visibility` to start or stop work when the Activity appears or goes into the background, and `App::on_focus` to react to window focus. `App::on_rest` lets an app reclaim memory when it goes into the background; `App::on_memory_warning` also runs on memory pressure. Rune releases disposable render caches without dropping app state.

If you host `RuneView` in your own Activity, forward `onStart`, `onResume`, `onPause`, `onStop`, `onDestroy`, `onTrimMemory`, and `onConfigurationChanged` (as `onHostConfigurationChanged`) to the view. Forward `onLowMemory` as `onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_COMPLETE)`. The view handles window focus itself.

On Android 11 and later, Rune reads the keyboard inset directly. On Android 8–10 the view uses the bottom window inset to detect overlap when it extends beyond the stable navigation bar inset.

### App directories and preferred languages

`rune::dirs::AppDirs::new("com.example.notes")` and `Prefs` use the Android app sandbox as soon as your Rust entry point runs. No `HOME` setup is needed.

| `AppDirs` method | Android path |
| --- | --- |
| `config()` | `filesDir/config/<id>` |
| `data()` | `filesDir/data/<id>` |
| `state()` | `noBackupFilesDir/state/<id>`, or `filesDir/state/<id>` |
| `cache()` | `cacheDir/<id>` |
| `logs()` | `cacheDir/<id>/logs` |
| `home()` | `filesDir` |
| `downloads()` | App-scoped external Downloads, or `None` if unavailable |

`RUNE_DIRS_ROOT` still overrides every writable path, but leaves `home()` in the sandbox.
An Android command-line program without a `RuneView` falls back to XDG and `HOME`.

`rune_i18n::system_languages()` returns the app's Android `LocaleList` in preference order (for example `["en-US", "de-DE"]`). `RuneActivity` refreshes it on configuration changes. A custom activity that handles locale changes itself should forward them with `runeView.onLocalesChanged(newConfig.locales)`. Include `locale|layoutDirection` in the activity's `android:configChanges` if you want those changes delivered without recreating the activity.

### Receive a deep link or App Link

Add a filter to your activity in `AndroidManifest.xml`. The gallery uses this one:

```xml
<activity
    android:name="dev.rune.RuneActivity"
    android:exported="true"
    android:launchMode="singleTask">
    <meta-data android:name="dev.rune.lib_name" android:value="android_gallery" />
    <intent-filter>
        <action android:name="android.intent.action.VIEW" />
        <category android:name="android.intent.category.DEFAULT" />
        <category android:name="android.intent.category.BROWSABLE" />
        <data android:scheme="rune-gallery" />
    </intent-filter>
</activity>
```

Register `App::on_open_url` to parse and route the link. For example, to send a URL to an installed gallery:

```sh
adb shell am start -a android.intent.action.VIEW -d 'rune-gallery://test?from=adb'
```

The first running page with the hook receives the URL in a UI-thread transaction. This works on a cold launch and while the app is running: `singleTask` delivers later links to the existing activity's `onNewIntent`.

For HTTPS [Android App Links](https://developer.android.com/training/app-links), define a separate filter with `android:autoVerify="true"`, declare your `https` scheme and host, and serve the matching Digital Asset Links file at `/.well-known/assetlinks.json` on that host. Custom schemes do not use `autoVerify`. Treat incoming URLs as untrusted input and validate the scheme, route, and arguments in your hook.

Custom hosts can forward `ACTION_VIEW` URLs from `onCreate` and `onNewIntent` to `RuneView.handleOpenUrl(url)`, or from Rust with `rune::android::handle_open_url(url)`.

### Accessibility

With Rune's default `accessibility` feature, TalkBack and UI Automator can read the current
Rune widget tree on their first query. Give controls accessible names with `El::label` when
their visible text does not already provide one.

Use `tx.announce("Saved", LiveRegion::Polite)` in a handler to report a change without moving
focus. Use `LiveRegion::Assertive` for messages that need immediate attention.

### Dialogs and the soft keyboard

Open **Open keyboard dialog** in `examples/android-gallery` and tap the text field.
Rune-kit dialogs, anchored menus and popovers, and toast regions stay inside the
visible area. Use `Dialog::footer` for actions that should stay visible while the
body scrolls, or `Dialog::bottom_aligned` for a sheet. On Android 11 and later,
overlays follow the system keyboard animation.

### Clipboard image copy (`RuneClipboardProvider`)

Plain text, HTML, sensitive secret copy, and image paste work out of the box. To also allow `Tx::copy_image` and rich image copies on Android, declare `dev.rune.RuneClipboardProvider` inside `<application>` in your `AndroidManifest.xml` (unexported, with temporary URI grants enabled so only the pasting app can read the image):

```xml
<provider
    android:name="dev.rune.RuneClipboardProvider"
    android:authorities="${applicationId}.rune.clipboard"
    android:exported="false"
    android:grantUriPermissions="true" />
```

When packaging directly with `aapt2` without Gradle, substitute your manifest `package` name for `${applicationId}` (for example `dev.rune.hello.rune.clipboard`). Apps that omit the `<provider>` entry receive `CopyImageError::Failed` on image copy without crashing or modifying the existing clipboard.

### Translucent surfaces

Pass `WindowOptions { transparent: true, ..Default::default() }` via `App::window_options` or `WindowSpec::options` (and leave the root element without an opaque fill) to composite per-pixel alpha over what sits behind the `RuneView`:

- `RuneView` automatically switches its `SurfaceHolder` format to `PixelFormat.TRANSLUCENT` (`setSurfaceTranslucent(true)`).
- Rune clears the surface to transparent black (`[0, 0, 0, 0]`) and configures a translucent swapchain composite alpha mode (`PreMultiplied`, `PostMultiplied` with straight-alpha conversion, or `Inherit` on Vulkan; premultiplied EGL buffer compositing on GLES).
- The hosting Android `Window` must also allow translucency for content behind it to show through: for an overlay window (such as `TYPE_ACCESSIBILITY_OVERLAY`) set `WindowManager.LayoutParams.format = PixelFormat.TRANSLUCENT` and a transparent window background; for an `Activity`, use a translucent theme (`android:windowIsTranslucent="true"`, `android:windowBackground="@android:color/transparent"`). When compositing `RuneView` over sibling Android `View`s inside the same window, call `setZOrderOnTop(true)` (or `setZOrderMediaOverlay(true)` over another `SurfaceView`) on `RuneView`.
- `View.alpha` multiplies the whole surface layer uniformly and does not enable per-pixel surface transparency; leave `View.alpha` at `1.0` and use `WindowOptions::transparent` instead.
