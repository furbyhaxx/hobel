# Android

Hobel runs natively on Android without `winit`'s event loop at runtime: a small Kotlin host (`dev.hobel.HobelActivity` and `dev.hobel.HobelView`) owns an Android `SurfaceView` and `Choreographer`, and drives Hobel's `LayerHost` directly over an `ANativeWindow` via JNI.

## Receive keyboard images

Add an attachment handler to an editable field to let keyboards offer matching items:

```rust
text_input(&chat.draft, style)
    .on_edit(|chat: &mut Chat| &mut chat.draft)
    .on_ime_content(&["image/png", "image/gif", "image/webp"], |chat: &mut Chat, item, _| {
        chat.attachments.push(item);
    })
```

Use exact MIME types. Hobel reads up to 8 MiB off the UI thread and releases the temporary URI grant.
The handler gets an owned `ImeContent` with encoded bytes, declared MIME type, optional label and optional link URI.
Validate the bytes before displaying them. The text stays unchanged. Secure and read-only fields reject content,
as do stale connections. Use `TestApp::commit_ime_content` to exercise a handler without a keyboard.

## Architecture (S1)

- **Rust host (`crates/hobel/src/platform/android/`)**:
  - `machine.rs`: pure lifecycle state machine covering surface creation, resize/rotation, `surfaceDestroyed`/`surfaceCreated` trips, `onPause`/`onResume`, Choreographer scheduling deduplication, insets, dark mode, and Back navigation.
  - `host.rs`: JNI bridge bound in `JNI_OnLoad` via `RegisterNatives`, type-erasing `App<S>` into `LayerHost<S>` when `App::try_run` runs.
  - `logcat.rs`: forwards `stdout`, `stderr`, and Rust panics to Android logcat under tag `Hobel`.
- **Embedded surface (`hobel::embed::LayerHost`)**:
  - Accepts an `ANativeWindow *` via `LayerHost::from_native_window`.
  - Supports `LayerHost::detach_surface` and `LayerHost::attach_native_window` so the `Runtime<S>`, app state, and GPU device survive across Home/return surface destruction.
  - Uses `wgpu::Limits::downlevel_defaults()` automatically on adapters with 16 KiB uniform buffer limits (Android GLES) while supporting Vulkan and GLES.
- **Kotlin host (`crates/hobel/android/src/main/java/dev/hobel/`)**:
  - `HobelActivity`: full-screen edge-to-edge `Activity` requesting `Window.FEATURE_NO_TITLE` and `SOFT_INPUT_ADJUST_NOTHING`, reading the shared library name from manifest meta-data `dev.hobel.lib_name`, and launching Storage Access Framework document pickers for `HobelView`. Its transparent status and navigation bars draw dark icons in light mode and light icons in dark mode, whatever the manifest theme.
  - `HobelView`: `SurfaceView` + `Choreographer.FrameCallback` forwarding surface lifecycle, display density, system bars/display cutout, soft keyboard inset, dark mode, Back presses, `Intent.ACTION_VIEW` link launches, and Storage Access Framework document picks (`onDocumentPick`, `onDocumentPickActivityResult`, `deliverDocumentPick`, `openDocumentFd`).
  - `HobelClipboard` / `HobelClipboardProvider`: wraps Android's `ClipboardManager` for plain text, HTML, sensitive secrets (`ClipDescription.EXTRA_IS_SENSITIVE`), change revisions (`OnPrimaryClipChangedListener`), image paste via `ContentResolver`, and image copy via an unexported `ContentProvider`.
- **Document and photo pickers (`Tx::pick_file`, `Tx::pick_files`, `Tx::pick_photos`, `Tx::pick_save_file`)**:
  - Handle-based dialogs launch `ACTION_PICK_IMAGES` for a single image MIME filter on Android 13+, `ACTION_OPEN_DOCUMENT` for other open requests, and `ACTION_CREATE_DOCUMENT` for saves.
  - Picked `content://` URIs are wrapped in `FileHandle::from_provider` backed by `ContentResolver.openFileDescriptor(..).detachFd()`, streaming directly through `std::fs::File` without copying into app cache.
  - Path-based dialogs (`open_file`, `open_files`, `save_file`, `open_folder`) are refused with a `FileDialogError`. Embedding hosts with their own `Activity` set `HobelView.onDocumentPick` and hand the result back via `onDocumentPickActivityResult` or `deliverDocumentPick`.
- **Insets**:
  - Hardware system bars and display cutouts map to `Cx::safe_area()` (`[top, right, bottom, left]` in dp).
  - Soft keyboard overlap is separate from the hardware safe area, so it does not widen `El::on_edge_drag` bands.

## Build and run an APK

From a Hobel checkout, use the CLI to include the gallery's launcher, widget and alarm settings:

```sh
cd examples/android-gallery
hobel run -d android
```

The gallery opens on a page that shows what Android reports to Hobel (app data folder,
languages, text size, reduced motion, insets, the last link) and a button for each demo:
the component gallery, a keyboard dialog, a native message dialog, a media session, system bar
icons, notifications, and media.

Or use the installed [Hobel CLI](crates/hobel-cli/README.md) in your own app:

```sh
cd my-app
hobel doctor --android
hobel run -d android
```

Builds need a Linux or macOS host, Python 3.10+, JDK 17+, the Kotlin command-line compiler, and the Android SDK and NDK. Set `ANDROID_HOME` to the SDK directory. Install the SDK packages and the Rust targets for the ABIs you want to build:

```sh
sdkmanager 'platforms;android-35' 'build-tools;36.0.0' 'ndk;28.2.13676358' platform-tools
rustup target add aarch64-linux-android x86_64-linux-android
```

Use `hobel devices` to get a serial, then `hobel run -d SERIAL` to target that device. `hobel logs -d SERIAL` streams the `Hobel` tag. The legacy `scripts/android-run.sh` still defaults to building, installing, and launching `examples/android-hello` for `x86_64`; use `--build-only` to skip the device.

## Inspect a running debug app

Choose a fresh token and launch the debug APK through its inspector-only activity alias. `serial` is the ID from `hobel devices` and `app_id` is your Android application ID.

```sh
export HOBEL_INSPECT_TOKEN="$(openssl rand -hex 24)"
adb -s "$serial" shell am force-stop "$app_id"
adb -s "$serial" shell am start -n "$app_id/dev.hobel.HobelInspect" \
  --ei hobel.inspect.port 19847 --es hobel.inspect.token "$HOBEL_INSPECT_TOKEN"
hobel inspect -d "$serial" --snapshot
```

The debug APK builder adds the alias with `android.permission.DUMP`, which the adb shell holds, and `android.permission.INTERNET` for the app's loopback listener. The standard launcher ignores inspector extras, and release APKs do not get the alias. In a custom Gradle host, declare the same alias and network permission in the **debug** manifest only, with the alias targeting `dev.hobel.HobelActivity` and requiring `android.permission.DUMP`.

Use the keys from `--snapshot` to drive the running app from your host:

```sh
hobel inspect -d "$serial" --screenshot before.png
hobel inspect -d "$serial" --tap editor --type 'Field notes' --settle --screenshot after.png
hobel inspect -d "$serial" --swipe 180,550,180,160 --burst scroll.png --frames 12 --duration-ms 300
hobel inspect -d "$serial" --script flow.json
```

The CLI forwards the connection over adb; Hobel handles the input and renders the images. Coordinates are in logical points, not device pixels. A `.png` burst path writes a contact sheet; a directory path writes numbered PNGs plus `manifest.json` with frame timings.

For example, `flow.json` can tap an element, wait for it to settle, and capture the result:

```json
[
  {"type":"tap","target":"key:editor"},
  {"type":"type","text":"Field notes"},
  {"type":"settle"},
  {"type":"screenshot","out":"editor.png"}
]
```

Use `hobel screenshot -d "$serial" -o before.png` for a one-shot live capture, or `hobel inspect --help` for all options.

## Build for distribution

```sh
hobel build apk --abi all --release --build-number 2 --build-name 1.0.1
hobel build aab --abi all --release --build-number 2 --build-name 1.0.1
```

- `--abi all` packages `arm64-v8a` and `x86_64` in one APK. `armeabi-v7a` is not supported. With neither `--abi` nor a device action, the default is `arm64-v8a`; with a device action, the packager chooses a supported ABI from the device.
- Artifacts go under Cargo's target directory in `android/<package>/<abi>/`, with release artifacts in `release/`. Pass `--out` to change the directory. Release packaging strips the copied Rust library and checks its JNI entry point and native dependencies before signing.
- Upgrades need the same signing key. Local builds reuse `~/.android/debug.keystore`; even a `--release` build uses that debug key unless you provide a distribution key. If an old APK used a different key, reinstalling it with the same package name requires removing the old app and its data first.
- For distribution, set `HOBEL_ANDROID_KS`, `HOBEL_ANDROID_KS_ALIAS`, and `HOBEL_ANDROID_KS_PASS` in your shell or CI secret store. Set `HOBEL_ANDROID_KEY_PASS` if the private key has a different password.
- For an Android App Bundle, install `bundletool` on `PATH` or set `BUNDLETOOL_JAR` to the [standalone JAR](https://github.com/google/bundletool/releases). Use the APK for `adb install`; the bundle is for an app store or `bundletool build-apks`.
- Set `id`, `name` and `icon` under `[app]` in `Hobel.toml`. The packager makes an adaptive icon from the PNG, so it fills whatever shape the launcher uses. Draw a full square, 1024 px wide, and keep the mark in the middle two thirds; a logo on transparency is placed on white. To draw your own layers, put `mipmap-anydpi-v26/hobel_launcher.xml` in the `res/` folder beside `AndroidManifest.xml`; it replaces the generated one.

Run `hobel build --help` for CLI options. The lower-level `scripts/android-app --help` lists additional packaging flags.

## Writing an Android Hobel app

`hobel create my-app --platforms desktop,android` creates a desktop and Android starter, including the manifest. For an existing crate, add `[lib]` with `crate-type = ["cdylib", "rlib"]` in `Cargo.toml` and export the entry point with `hobel::android_main!`:

```rust,ignore
use hobel::{App, AppSpec, Cx, El, col, text};

fn view(_: &(), cx: &mut Cx<()>) -> El {
    let [top, right, bottom, left] = cx.safe_area();
    let bottom = bottom.max(cx.keyboard_inset());
    col().w_full().h_full().pt(top).pr(right).pb(bottom).pl(left).child(text("Hello"))
}

pub fn start() {
    App::new(AppSpec::new("Hello", (360.0, 800.0), || (), view)).run();
}

hobel::android_main!(start);
```

Hobel keeps app content above the soft keyboard by default, including a bottom composer outside a scroll view.
For manual placement, read `cx.keyboard_inset()` in your view to opt out.
Use `bottom.max(cx.keyboard_inset())` as above to avoid adding the keyboard and safe-area insets together.

Use `cx.has_hardware_keyboard()` for shortcut hints. `HobelActivity` tracks exposed keyboards and external alphabetic input devices independently of touch controls and the software keyboard.

**Return from the Android entry function.** `App::try_run`, `App::run`, and the `run_windows` family register the app or window factory and return immediately on Android. `Ok(())` means registration succeeded, not that your app closed or the first frame rendered. Android's Activity drives Hobel from its event loop. Do not wait after the call, start a competing event loop, or call `std::process::exit`.

If there is no `AndroidManifest.xml` next to `Cargo.toml`, the packager creates one with the Hobel launcher activity, shared library name, and clipboard provider. Keep a custom manifest there or pass `--android-manifest`; the script compiles a `res/` directory beside it. `--scheme my-app` adds a browsable intent filter for `my-app:` links to `HobelActivity` and sets `singleTask` so an existing Activity can receive the intent. `--permission RECORD_AUDIO` adds a manifest declaration; permissions that Android grants at runtime still need an in-app request. `--media-playback` adds `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MEDIA_PLAYBACK`, and the `dev.hobel.HobelMediaService` declaration (`android:foregroundServiceType="mediaPlayback"`) for background audio apps using `hobel::MediaControls`.

For a custom manifest, declare `dev.hobel.HobelActivity` with `android:theme="@android:style/Theme.DeviceDefault.NoActionBar"` and `android:windowSoftInputMode="adjustNothing"`. Set `dev.hobel.lib_name` on the Activity to your Cargo library name without `lib` or `.so` (the packager sets this automatically on `HobelActivity`).

Use this Activity attribute to keep the Rust app alive across rotation, split-screen resizing, and changes to locale, density, text size, and dark mode:

```xml
android:configChanges="orientation|keyboardHidden|keyboard|screenSize|smallestScreenSize|locale|layoutDirection|fontScale|screenLayout|density|uiMode"
```

### System preferences and lifecycle

Scale your type ramp with `Cx::system_text_scale()`, or pass it to `Cx::zoom()` if the whole interface should grow. `Cx::system_dark()`, `Cx::system_reduced_motion()`, `Cx::system_increased_contrast()`, and `Cx::accent()` also update while the app is running. Hobel treats the Android animator duration setting of zero as reduced motion. Accent colors come from the device's dynamic palette on Android 12 and later, or the Activity theme's `colorAccent` on older versions.

Use `App::on_visibility` to start or stop work when the Activity appears or goes into the background, and `App::on_focus` to react to window focus. `App::on_rest` lets an app reclaim memory when it goes into the background; `App::on_memory_warning` also runs on memory pressure. Hobel releases disposable render caches without dropping app state.

If you host `HobelView` in your own Activity, forward `onStart`, `onResume`, `onPause`, `onStop`, `onDestroy`, `onTrimMemory`, and `onConfigurationChanged` (as `onHostConfigurationChanged`) to the view. Forward `onLowMemory` as `onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_COMPLETE)`. The view handles window focus itself.

On Android 11 and later, Hobel reads the keyboard inset directly. On Android 8–10 the view uses the bottom window inset to detect overlap when it extends beyond the stable navigation bar inset.

### Spellchecking

Enable `.spellcheck(true)` on an editable field to check words with Android's selected spell
checker. Select an underlined word to see replacements in the floating toolbar. Learn Spelling
remembers the word for this process and asks Android to add it to the user dictionary, which
some devices restrict. Secure fields are never checked.

No dictionary files or extra permissions are required. To support devices without a checker,
enable the `hunspell` feature and register a dictionary with `hobel::spell::add_dictionary`.
Registered dictionaries take precedence for matching language tags. Use `hobel::spell::set_languages`
to choose dictionaries explicitly instead of following the device languages.

### Mouse, pen, and window resizing

A mouse hovers and clicks like it does on desktop. A secondary click opens an element's context
menu, and the wheel scrolls the content under the pointer with Android's scroll distance.
Text selected with a mouse gets the text toolbar without touch handles; the next tap brings
the handles back. Finger and pen contact use touch gestures, including the touch-and-hold
delay. Pens and erasers use a 4-point movement threshold. For a single finger the host
converts `ViewConfiguration.scaledTouchSlop` to points using the display density.
Single-finger double taps use `ViewConfiguration.getDoubleTapTimeout()` independently of mouse clicks.
Invalid movement thresholds fall back to 8 points. Changes apply to the next contact.
Rebuild the Kotlin host and native library together when updating the JNI bindings.
A hovering pen can highlight controls and show tooltips.

Read `Drag::touch` or `PointerEvent::touch` for the contact's `TouchSample`. It carries the
tool (`TouchTool::Stylus` or `TouchTool::Eraser` for pens), pressure, tilt and orientation,
including historical moves. Pressure can exceed 1. Both angles are in radians: tilt from
perpendicular and orientation clockwise from screen up. Unsupported axes read as zero.
Ordinary mouse events have no contact sample.
With touch exploration enabled, TalkBack receives accessibility hover instead.

The viewport and insets follow a live resize without replacing the Rust page or restarting its
editor. Set the `android:configChanges` attribute above to keep the same Activity in portrait,
landscape, split-screen, and freeform windows.

### Back gestures

Set `android:enableOnBackInvokedCallback="true"` on `<application>` in a custom manifest.
The generated manifest already opts in.

On Android 14 and later, Hobel claims Back when it can dismiss a modal or popover, leave a
stacked page, or clear text focus. A cancelled swipe leaves the page untouched. At the root,
with no Hobel Back target, Android owns the gesture and plays the system navigation animation.
If the soft keyboard is open, Back closes it first and the app stays as it is; the next Back
reaches Hobel. An open text
toolbar (Cut, Copy, Paste) closes first, before the keyboard, and the selection collapses to a
caret at its moving end (selected static text is deselected), as in Android's own text fields.

Hobel routes a committed Back through `Key::Escape`. `tx.key_from_back()` tells it from Escape
on a keyboard, for an app that has its own use for that key: a terminal sends Escape to its
program and leaves Back alone. In a test, `TestApp::press_back` presses Back and returns whether
anything took it.

Hobel cannot know whether an arbitrary `on_key`, `on_key_capture`, or other key handler will
consume Escape without running it.
When such a handler could take Escape, Hobel registers for Back and calls the handler only
on commit. If it declines and nothing else handles Back, the Activity goes back without
the predictive system animation. Prefer a mounted `El::on_escape` for dismissible panels.
Android 13 uses a discrete callback; Android 8–12 use the legacy Back press.

### App directories and preferred languages

`hobel::dirs::AppDirs::new("com.example.notes")` and `Prefs` use the Android app sandbox as soon as your Rust entry point runs. No `HOME` setup is needed.

| `AppDirs` method | Android path |
| --- | --- |
| `config()` | `filesDir/config/<id>` |
| `data()` | `filesDir/data/<id>` |
| `state()` | `noBackupFilesDir/state/<id>`, or `filesDir/state/<id>` |
| `cache()` | `cacheDir/<id>` |
| `logs()` | `cacheDir/<id>/logs` |
| `home()` | `filesDir` |
| `downloads()` | App-scoped external Downloads, or `None` if unavailable |

`HOBEL_DIRS_ROOT` still overrides every writable path, but leaves `home()` in the sandbox.
An Android command-line program without a `HobelView` falls back to XDG and `HOME`.

`hobel_i18n::system_languages()` returns the app's Android `LocaleList` in preference order (for example `["en-US", "de-DE"]`). `HobelActivity` refreshes it on configuration changes. A custom activity that handles locale changes itself should forward them with `hobelView.onLocalesChanged(newConfig.locales)`. Include `locale|layoutDirection` in the activity's `android:configChanges` if you want those changes delivered without recreating the activity.

### Receive a deep link or App Link

Add a filter to your activity in `AndroidManifest.xml`. The gallery uses this one:

```xml
<activity
    android:name="dev.hobel.HobelActivity"
    android:exported="true"
    android:launchMode="singleTask">
    <meta-data android:name="dev.hobel.lib_name" android:value="android_gallery" />
    <intent-filter>
        <action android:name="android.intent.action.VIEW" />
        <category android:name="android.intent.category.DEFAULT" />
        <category android:name="android.intent.category.BROWSABLE" />
        <data android:scheme="hobel-gallery" />
    </intent-filter>
</activity>
```

Register `App::on_open_url` to parse and route the link. For example, to send a URL to an installed gallery:

```sh
adb shell am start -a android.intent.action.VIEW -d 'hobel-gallery://test?from=adb'
```

The first running page with the hook receives the URL in a UI-thread transaction. This works on a cold launch and while the app is running: `singleTask` delivers later links to the existing activity's `onNewIntent`.

For HTTPS [Android App Links](https://developer.android.com/training/app-links), define a separate filter with `android:autoVerify="true"`, declare your `https` scheme and host, and serve the matching Digital Asset Links file at `/.well-known/assetlinks.json` on that host. Custom schemes do not use `autoVerify`. Treat incoming URLs as untrusted input and validate the scheme, route, and arguments in your hook.

Custom hosts can forward `ACTION_VIEW` URLs from `onCreate` and `onNewIntent` to `HobelView.handleOpenUrl(url)`, or from Rust with `hobel::android::handle_open_url(url)`.

### Accessibility

With Hobel's default `accessibility` feature, TalkBack and UI Automator can read the current
Hobel widget tree on their first query. Give controls accessible names with `El::label` when
their visible text does not already provide one.

Use `tx.announce("Saved", LiveRegion::Polite)` in a handler to report a change without moving
focus. Use `LiveRegion::Assertive` for messages that need immediate attention.

### Dialogs and the soft keyboard

In `examples/android-gallery`, tap **Keyboard dialog**, then **Open keyboard dialog**, and tap the text field.
Hobel-kit dialogs, anchored menus and popovers, and toast regions stay inside the
visible area. Use `Dialog::footer` for actions that should stay visible while the
body scrolls, or `Dialog::bottom_aligned` for a sheet. On Android 11 and later,
overlays follow the system keyboard animation.

### Autofill text fields

Set `.autofill(Autofill::Username)` on the sign-in field and
`.secure().autofill(Autofill::CurrentPassword)` on the password field. Bind both fields to their
`TextEdit` with `.on_edit(...)`. Android 8.0 and later can fill them together when the user has an
autofill service enabled. Use `Autofill::NewPassword` for sign-up or password changes and
`Autofill::OneTimeCode` for verification codes.

Only explicitly hinted fields are shared. `Autofill::Off` excludes a field. To separate forms on
the same page, wrap each in `.role("form")`; dialogs also define a separate scope. Use
`El::on_submit` on a field or `.default_button()` on the form's submit button to let Android
offer to save the submitted values.

### Notifications

To ask for permission and post notifications with [`hobel-notify`](crates/hobel-notify), target
Android API 33 or later and add this outside `<application>` in `AndroidManifest.xml`:

```xml
<uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
```

Install `hobel_notify::on_click` at app launch. Call `hobel_notify::request_permission` in response
to a user action, then post when the callback reports `permission.is_allowed()`. Android 8–12 have
no prompt; the same call reports the current setting. Posting by itself never prompts.

```rust,ignore
hobel_notify::on_click(|click| {
    println!("Opened {} via {:?}", click.id, click.action());
});
// From a button or other user action:
hobel_notify::request_permission(|permission| {
    if permission.is_allowed() {
        hobel_notify::post(&hobel_notify::Notification::new("ready", "Export ready")
            .body("Tap to return to the app.")
            .action("open", "Open"));
    }
});
```

In `examples/android-gallery`, tap **Notifications**, then **Request permission** and **Post notification**. Open the
notification shade and tap **Open demo** to see the action id returned to the gallery.

`HobelActivity` delivers a tap on the notification or one of its buttons whether the app is
already running or Android needs to start it. Treat click data as untrusted input because the
launcher activity is exported. Keep incoming deep links on the separate `ACTION_VIEW` path.

Notifications are silent by default and `sound(true)` uses a separate channel with the system
sound. The channels use the app label unless `hobel_notify::register` supplies a name. Users can
change their settings for each channel.

The launcher icon is used as the small notification icon by default. Supply a monochrome icon
by putting this inside `<application>`:

```xml
<meta-data android:name="dev.hobel.notification_icon" android:resource="@drawable/ic_stat_notification" />
```

Custom host activities should pass an Activity context to `HobelView`, forward `onCreate`
(after constructing the view) and `onNewIntent` to `HobelNotify.deliver`, and call
`HobelNotify.detach` in `onDestroy`. The permission prompt goes through `HobelPermissions`, so
also wire that helper as described under runtime permissions.

### Remote push

Choose one connector per app. Both report `PushStatus` through `hobel_notify::on_push_token`
and `PushMessage` through `on_push_message`. Install both handlers at startup. Send each
new endpoint or token to your server, remove revoked addresses, and keep callbacks short:
they run on the delivery thread. Posting a visible notification is a separate operation.

Both adapters load the app library even when Android starts the process without a window.
If it isn't `libhobel_app.so`, set `<meta-data android:name="dev.hobel.lib_name"
android:value="my_library" />` on **the application**, not just the activity. Loading the
library registers JNI but does not start the UI. For immediate cold-start processing, install
the Rust handlers from your application's own initialization hook before delivery. Otherwise
the latest status and up to 32 messages (64 KiB each) wait in memory until handlers attach.
They do not survive process death.

#### UnifiedPush without Play Services

Add this query directly under `<manifest>` so the host can check the selected distributor:

```xml
<queries>
    <intent><action android:name="org.unifiedpush.android.distributor.REGISTER" /></intent>
</queries>
```

Add the following inside `<application>` in the app manifest. Neither component is enabled
by the default Hobel manifest.

```xml
<receiver android:name="dev.hobel.HobelUnifiedPush" android:exported="true">
    <intent-filter>
        <action android:name="org.unifiedpush.android.connector.NEW_ENDPOINT" />
        <action android:name="org.unifiedpush.android.connector.REGISTRATION_FAILED" />
        <action android:name="org.unifiedpush.android.connector.TEMP_UNAVAILABLE" />
        <action android:name="org.unifiedpush.android.connector.UNREGISTERED" />
        <action android:name="org.unifiedpush.android.connector.MESSAGE" />
    </intent-filter>
</receiver>
<service android:name="dev.hobel.HobelPushBinding" android:exported="true">
    <intent-filter>
        <action android:name="org.unifiedpush.android.connector.RAISE_TO_FOREGROUND" />
    </intent-filter>
</service>
```

After `HobelView` attaches, call `hobel_notify::register_unified_push(distributor, None)`
with the package name of the distributor the user selected. Pass `Some(vapid_public_key)`
if your server uses VAPID. `Ok(())` means queued, not registered. Repeat at launch to refresh
the endpoint. The [UnifiedPush receiver](https://unifiedpush.org/developers/spec/android/)
checks a private random connection token, acknowledges message IDs and forwards the raw
`bytesMessage` to `PushMessage.payload`. Your app handles Web Push key exchange and RFC 8291
decryption. Do not trust payloads before authenticating them. Use `unregister_unified_push()`
to discard the connection token and contact the distributor; switching packages does this too.

#### Optional Firebase token adapter

In a Firebase-enabled Gradle flavor, [configure FCM](https://firebase.google.com/docs/cloud-messaging/android/client)
and copy [HobelFirebaseMessagingService.kt](crates/hobel/android/templates/HobelFirebaseMessagingService.kt)
into that flavor's Kotlin sources. Add this service inside `<application>`:

```xml
<service android:name="dev.hobel.HobelFirebaseMessagingService" android:exported="false">
    <intent-filter><action android:name="com.google.firebase.MESSAGING_EVENT" /></intent-filter>
</service>
```

The template targets the registration-token API (`onNewToken`, deprecated in Firebase
Messaging 26), not Firebase installation IDs. At startup, also forward the current token via
`HobelNotify.pushStatus(HobelNotify.PushState.FCM, token)` after `HobelNotify.attachPush(context)`;
the service only reports changes. Send **data-only** messages for background delivery:
`PushMessage.id` receives the FCM ID and `payload` contains the entire data map as UTF-8 JSON.
[Notification messages](https://firebase.google.com/docs/cloud-messaging/android/receive)
can go straight to the system tray. On sign-out, remove the server mapping, unregister with
Firebase, then call `hobel_notify::unregister_push` to clear local state.

### Clipboard image copy (`HobelClipboardProvider`)

Plain text, HTML, sensitive secret copy, and image paste work out of the box. To also allow `Tx::copy_image` and rich image copies on Android, declare `dev.hobel.HobelClipboardProvider` inside `<application>` in your `AndroidManifest.xml` (unexported, with temporary URI grants enabled so only the pasting app can read the image):

```xml
<provider
    android:name="dev.hobel.HobelClipboardProvider"
    android:authorities="${applicationId}.hobel.clipboard"
    android:exported="false"
    android:grantUriPermissions="true" />
```

The Hobel packager replaces `${applicationId}` with the final application ID. If you invoke `aapt2` yourself, substitute the ID before linking. Without this provider, image copy returns `CopyImageError::Failed` without modifying the clipboard.

## Launcher actions and home widgets

Start with [the gallery configuration](examples/android-gallery/Hobel.toml) and its [resources](examples/android-gallery/res).
`hobel run` and `hobel build apk` / `aab` register providers, generate shortcut XML and merge the manifest.
Resource references resolve beside the app's `AndroidManifest.xml`, in `res/`. Without the CLI, run this at the repository root:

```sh
scripts/android-app examples/android-gallery --install --launch \
  --scheme hobel-gallery --alarms --exact-alarms --alarm-clock --background-jobs \
  --app-shortcut '{"id":"new","label":"@string/new_session","icon":"@drawable/ic_new_session","url":"hobel-gallery://home/new"}' \
  --home-widget '{"id":"sessions","label":"@string/recent_sessions","empty":"@string/open_app","url":"hobel-gallery://home/list"}' \
  --home-widget '{"id":"favorites","label":"@string/favorite_sessions","empty":"@string/open_app","url":"hobel-gallery://home/list"}'
```

### Open a session from the launcher

Long-press the gallery icon. **New session** is a manifest shortcut. It works before the first app launch.
After opening the gallery, publish recents and long-press again. The launcher decides how many entries to show.

```rust,ignore
use hobel::app_shortcuts::{self, Action};

let orchard = Action::new("a7", "Orchard", "hobel-gallery://home/session/a7");
app_shortcuts::publish(vec![orchard], |result| match result {
    Ok(list) => eprintln!("{} published, {} omitted", list.published.len(), list.omitted.len()),
    Err(error) => eprintln!("{error}"),
});
```

Use stable opaque IDs. Anyone who sees the home screen can read labels. Validate the whole URL and the current account
in `App::on_open_url`, even for a cold start. Opening a composer must leave any existing draft intact.
Call `report_used` after a successful open. Publish the new order after a change. A throttled publication returns
the actual manager state and retries the latest list on resume. Removing a recent leaves its pin intact.
Use `update` for a pinned-only rename, `disable` for deletion or sign-out, and `enable` after authorization.
Call `request_pin` on a tap. `Requested` means the launcher received the request. Check `pinned` for the result.

### Put a card on the home screen

```rust,ignore
use hobel::home_widgets::{self, Card};

let card = Card::new("Recent sessions", "New session", "hobel-gallery://home/new")
    .row("Orchard", "hobel-gallery://home/session/a7");
home_widgets::publish("sessions", card, |result| {
    if let Err(error) = result { eprintln!("{error}"); }
});
```

1. Publish a default, then add two copies from the launcher's Widgets picker. `request_pin` offers placement on supporting launchers.
2. Query `instances("sessions", reply)` and pass a live ID to `publish_instance`. Resize one copy. A compact card shows the primary action. An expanded card adds up to three linked rows. Large text can reduce the row count. Keep labels short.
3. Use `clear_instance` to fall back to the default. On sign-out call `clear` for **each** kind and reject links to signed-out data.

The launcher hosts Android `RemoteViews`, so cards contain native text and links rather than arbitrary `El` trees.
Cards are limited to 16 KiB of encoded JSON. Content is saved privately on the device. A resize loads the snapshot
without starting Rust. There is no periodic widget timer. After a background sync, publish from `background::on_run`
and wait for completion on that job's worker before returning. Never block the UI thread.

All three Android APIs call the supplied closure once, sometimes inline. Send UI changes through `AppHandle::update`.
Other platforms and headless hosts report `Unsupported` for valid requests.

## Build an alarm clock

Run [Hobel Alarm Clock](examples/android-alarm-clock/README.md) or build it directly:

```sh
scripts/android-app examples/android-alarm-clock --alarm-clock --full-screen-alarms \
  --icon examples/android-alarm-clock/assets/icon.png --install --launch
```

In `Hobel.toml`, set `alarm_clock = true` under `[app.capabilities]`. Only qualifying apps should also set
`full_screen_alarms = true`. Review [Play declarations](https://support.google.com/googleplay/android-developer/answer/13392821).
Ask for notifications with `hobel_notify::request_permission`. Check `alarms::exact_access` separately.
Let the user open `open_exact_settings` and recheck on focus return. Missing exact access fails the request.
`full_screen_access` and `open_full_screen_settings` affect presentation only. Android can show a notification instead.

```rust,ignore
use hobel::alarms::{self, AlarmClock, Tone, When};
use std::time::Duration;

let wake = AlarmClock::new("morning", When::weekly_local(7, 15, 0b001_1111), "Wake up")
    .tone(Tone::Bundled("hobel_alarm_bell".into()))
    .vibrate(true)
    .snooze_for(Duration::from_secs(600))
    .ring_for(Duration::from_secs(900));
alarms::arm(wake, |result| match result {
    Ok(entry) => eprintln!("Next: {} {}", entry.next, entry.warning),
    Err(error) => eprintln!("Could not save: {error}"),
});
```

Use `once_local` for the next matching time. Weekly masks start at Monday. `daily_local` and `weekly_local`
follow the device zone, shift through daylight-saving gaps and use the first occurrence in an overlap.
Use `at` for Unix milliseconds and `after` for an elapsed timer. `next` previews the local date and time.
Re-arm the same ID to edit it. `set_enabled` retains the definition; `cancel` deletes it.

Read `list` at startup and on resume. Keep an `alarms::subscribe` handle to refresh active controls while open.
Pass `Entry.occurrence` to `snooze` or `dismiss`, **never the definition ID**. A stale control cannot silence a newer attempt.
For `hobel-alarm://show/<key>`, look up `Entry.key` in the current list. Never change a schedule on a link alone.

`AlarmManager.setAlarmClock` wakes the app. Its private foreground service loops the alarm tone and vibrates.
The notification and lock screen share controls. Android volume, focus and Do Not Disturb still apply.
Choose `Tone::Silent` with vibration for a silent alarm. If a tone cannot be opened the service tries the offline bell.
Before first unlock, only scheduling and output data are available. Labels remain in credential-protected storage.
After reboot, a wake-up overdue by up to five minutes gets one recovery attempt. Older wake-ups are marked missed.
If alarms overlap, the earliest one owns the player. Dismissing it leaves the others' original stop times intact.
Power-off, force-stop and permission revocation can prevent delivery. Inspect outcomes and warnings after reopening.

**Test on a phone before relying on it.** Set a PIN and allow notifications and exact alarms. Arm a wake-up,
reboot without unlocking, turn off the display and listen. Confirm vibration, snooze while locked, hear the next ring
and dismiss it. Unlock and check for duplicate playback. Repeat with full-screen access denied.
An emulator, a posted notification and a successful player call cannot establish audibility.

## Schedule a reminder

Use `alarms = true` for a notification without a ringing service. Add `exact_alarms = true` only for exact reminders.
For deferrable periodic sync use `background` instead.

```rust,ignore
use hobel::alarms::{self, Alarm, Timing, When};
let review = Alarm::new("review", When::daily_local(8, 30), "Review notes")
    .body("Open your notebook").timing(Timing::WhileIdle).sound(true);
alarms::schedule(review, |result| {
    if let Err(error) = result { eprintln!("{error}"); }
});
```

`Flexible` can wait through idle. `WhileIdle` permits inexact idle delivery. `Exact` can be delayed by Doze;
`ExactWhileIdle` is still subject to idle quotas. Reminders use the usual silent or sound channel and resume after unlock.
Reschedule the ID to replace it. `cancel` leaves already posted notifications alone. In `hobel_notify::on_click`,
check the `hobel.reminder.` tag and `click.get("alarm_id")`. Treat the ID as untrusted input.

Clocks and reminders share a limit of 128 saved definitions, including disabled ones. Cancel unused IDs to make room.
Each stored request including its private details must fit in 8 KiB. A replacement can reuse its existing slot.
`list` shows the latest outcome. `Posted` means Android accepted the notification. `Blocked` means posting failed.
`Interrupted` means the receiver consumed the reminder but could not confirm posting. It won't replay it on restart.

## Use `dev.hobel` in a Gradle app

Build the Kotlin host as an Android library archive (AAR) with Gradle 8.13, JDK 17+, Android SDK platform 36, and Build Tools 36.0.0:

```sh
gradle -p crates/hobel/android assembleRelease
# Output: crates/hobel/android/build/outputs/aar/hobel-android-release.aar
```

The AAR includes the Kotlin host, clipboard provider, and rules that keep JNI names intact when shrinking. It does not include your app's Rust library. Copy the AAR to your Android app module's `libs/` and add `implementation(files("libs/hobel-android-release.aar"))` and `implementation("org.jetbrains.kotlin:kotlin-stdlib:2.2.21")` in the `dependencies` block. A local AAR does not carry Maven dependency metadata.

Add your Cargo-built `lib<name>.so` files under `src/main/jniLibs/<abi>/` and register `HobelActivity` and its `dev.hobel.lib_name` meta-data in your app manifest as shown above. Build the AAR from the same Hobel revision your Rust crate uses.

### Register the same capabilities in an AAR host

The AAR supplies native components and templates. Your manifest opts in. Forward `onResume` and `onPause` to
`HobelView` and pass fresh incoming links once to `handleOpenUrl` if you replace `HobelActivity`. For
`dev.hobel.action.WIDGET`, forward the `dev.hobel.widget.route` string extra the same way. Validate it as an external link.
Use the same `dev.hobel.*` class names. Keep raw tones and custom shortcut drawables referenced only by name through shrinking.
Package tones uncompressed so `openRawResourceFd` can open them before unlock. Check the APK generated from the bundle
with `unzip -lv`: the `.wav` entry must say `Stored`. For custom extensions add them to Gradle's `androidResources.noCompress`.

- Add `<meta-data android:name="android.app.shortcuts" android:resource="@xml/hobel_shortcuts" />` to the launcher.
  Register `dev.hobel.HobelShortcutActivity` with `android:exported="false"`, `android:taskAffinity=""`,
  `android:excludeFromRecents="true"` and `android:theme="@android:style/Theme.NoDisplay"`. Inside it, map the action:
  `<meta-data android:name="hobel.static.new" android:value="hobel-gallery://home/new" />`.
  Use your installed package in `res/xml/hobel_shortcuts.xml`:

```xml
<shortcuts xmlns:android="http://schemas.android.com/apk/res/android">
    <shortcut android:shortcutId="hobel.static.new" android:shortcutShortLabel="@string/new_session" android:icon="@drawable/ic_new_session">
        <intent android:action="hobel.static.new" android:targetPackage="dev.hobel.gallery" android:targetClass="dev.hobel.HobelShortcutActivity" />
    </shortcut>
</shortcuts>
```

- For each widget kind, add `class HobelWidget_sessions : HobelWidgetProvider()` in package `dev.hobel`, changing `sessions`
  to the stable kind ID. Register it as a non-exported receiver with `android:label="@string/recent_sessions"`,
  `android.appwidget.action.APPWIDGET_UPDATE` and `android.intent.action.LOCALE_CHANGED`. Set receiver metadata
  `android.appwidget.provider` to `android:resource="@xml/hobel_widget_sessions"`, `dev.hobel.widget.empty` to
  `android:resource="@string/open_app"` and `dev.hobel.widget.url` to `android:value="hobel-gallery://home/list"`.
  Put this in `res/xml/hobel_widget_sessions.xml`:

```xml
<appwidget-provider xmlns:android="http://schemas.android.com/apk/res/android"
    android:initialLayout="@layout/hobel_widget_empty" android:previewLayout="@layout/hobel_widget_preview"
    android:minWidth="120dp" android:minHeight="96dp" android:resizeMode="horizontal|vertical"
    android:widgetCategory="home_screen" android:updatePeriodMillis="0" />
```

- For clocks or reminders set application metadata `dev.hobel.alarm_clock` or `dev.hobel.alarms` to `android:value="true"`.
  Add `dev.hobel.exact_alarms` for exact reminders and `dev.hobel.full_screen_alarms` for full-screen clocks.
  Declare `POST_NOTIFICATIONS`, `RECEIVE_BOOT_COMPLETED`, `WAKE_LOCK`, plus `SCHEDULE_EXACT_ALARM` for either exact path.
  Under `dev.hobel.alarms`, register `HobelAlarmReceiver` and `HobelAlarmBootReceiver`. The latter listens for
  `android.intent.action.{LOCKED_BOOT_COMPLETED,BOOT_COMPLETED,MY_PACKAGE_REPLACED,TIME_SET,TIMEZONE_CHANGED}`
  and `android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED` as individual actions.
- For clocks, add `VIBRATE`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_SYSTEM_EXEMPTED` and, only if opted in,
  `USE_FULL_SCREEN_INTENT`. Add `HobelAlarmControlReceiver`, `HobelAlarmService` with `android:foregroundServiceType="systemExempted"`,
  and `HobelAlarmActivity` with empty task affinity and exclusion from Recents. All alarm components are non-exported
  and `android:directBootAware="true"`. Keep your `Application` safe to start before unlock. Route `hobel-alarm://show/`
  to the normal launcher after unlock. Inspect the merged manifest and check channel and special access settings if delivery fails.
- Keep bundled tones uncompressed in the installed APK. `MediaPlayer` needs a seekable file descriptor.
  For a custom Gradle host, add `android { androidResources { noCompress += "wav" } }` and list any other tone extensions.
  Check the APK generated from the bundle, including the offline bell, after resource shrinking.

### Native message dialogs

```rust,ignore
hobel::MessageDialog::warning("Discard the draft?")
    .title("Unsaved changes")
    .ok_cancel("Discard", "Keep editing")
    .show_then(|result| {
        if result.clicked() == Some(0) {
            // Discard the draft.
        }
    });
```

Call `show_then` on the Hobel UI thread. It returns immediately, then delivers the result on that
thread after the native Android dialog closes. The dialog follows system light and dark mode.
Back and outside taps select the cancel button, or return `MessageResult::Dismissed` if none is set.

Without an attached Activity, the callback receives `MessageResult::Unsupported` instead of
waiting. The blocking `try_show` and `show` methods never present UI on Android.

The Android gallery's first page has a **Native message dialog** button.

### GPU selection

Hobel uses Vulkan first and only opens the GLES backend if Vulkan cannot create a compatible device.

### Translucent surfaces

Pass `WindowOptions { transparent: true, ..Default::default() }` via `App::window_options` or `WindowSpec::options` (and leave the root element without an opaque fill) to composite per-pixel alpha over what sits behind the `HobelView`:

- `HobelView` automatically switches its `SurfaceHolder` format to `PixelFormat.TRANSLUCENT` (`setSurfaceTranslucent(true)`).
- Hobel clears the surface to transparent black (`[0, 0, 0, 0]`) and configures a translucent swapchain composite alpha mode (`PreMultiplied`, `PostMultiplied` with straight-alpha conversion, or `Inherit` on Vulkan; premultiplied EGL buffer compositing on GLES).
- The hosting Android `Window` must also allow translucency for content behind it to show through: for an overlay window (such as `TYPE_ACCESSIBILITY_OVERLAY`) set `WindowManager.LayoutParams.format = PixelFormat.TRANSLUCENT` and a transparent window background; for an `Activity`, use a translucent theme (`android:windowIsTranslucent="true"`, `android:windowBackground="@android:color/transparent"`). When compositing `HobelView` over sibling Android `View`s inside the same window, call `setZOrderOnTop(true)` (or `setZOrderMediaOverlay(true)` over another `SurfaceView`) on `HobelView`.
- `View.alpha` multiplies the whole surface layer uniformly and does not enable per-pixel surface transparency; leave `View.alpha` at `1.0` and use `WindowOptions::transparent` instead.

### Play audio and record the microphone

`AudioOutput` plays PCM through Android's audio device without a manifest permission. It follows the default output and reopens the stream when Android disconnects it.

To use `Recorder`, add this line directly under `<manifest>` in `AndroidManifest.xml`:

```xml
<uses-permission android:name="android.permission.RECORD_AUDIO" />
```

Call `Recorder::to_file(path).start()` in response to a user action. Hobel requests access when needed and reports the result through `Recorder::state()`. Choose a writable app path ending in `.m4a` (AAC) or `.wav` (PCM).

Custom embedding activities using `HobelView` call `HobelPermissions.attach(this)` before creating the view, forward `onRequestPermissionsResult` to `HobelPermissions.deliver`, and call `HobelPermissions.detach(this)` during destruction. `HobelActivity` does this for you.

### Show lock-screen controls and share the speaker

`MediaControls` puts your player on the lock screen and in the notification shade, and tells you when another app needs the speaker. Set `media_playback = true` under `[app.capabilities]` in `Hobel.toml`.

```rust,no_run
# use hobel::{MediaAction, MediaControls, MediaPlaybackStatus};
# struct Player { controls: MediaControls, wants_play: bool, position: f64 }
# impl Player {
# fn start_output(&mut self) {}
# fn stop_output(&mut self) {}
/// The user pressed play.
fn play(&mut self) {
    self.wants_play = true;
    self.controls.request_focus();
    if self.controls.has_focus() {
        self.start(); // Linux and web grant at once.
    }
}

fn start(&mut self) {
    self.wants_play = false;
    self.start_output();
    self.controls.set_playback(MediaPlaybackStatus::Playing, self.position, 1.0);
}

/// Call on your player thread each time the waker passed to `set_waker` fires.
fn on_actions(&mut self) {
    for action in self.controls.take_actions() {
        match action {
            MediaAction::FocusGained if self.wants_play => self.start(),
            MediaAction::FocusLost => self.wants_play = false,
            MediaAction::Play => self.play(),
            MediaAction::Pause => {
                self.stop_output();
                self.controls.set_playback(MediaPlaybackStatus::Paused, self.position, 1.0);
            }
            _ => {}
        }
    }
}

/// The user pressed pause in your own UI.
fn user_pause(&mut self) {
    self.controls.cancel_resume();
    self.stop_output();
    self.controls.set_playback(MediaPlaybackStatus::Paused, self.position, 1.0);
}
# }
```

- **Answer on your player thread.** Android stops the UI loop while the app is hidden or the screen is off, so `poll` does not run then. Pass `set_waker` a waker that signals a thread of your own, and call `take_actions` there. A call or a headset button then pauses playback with the screen off.
- **Ask before you play.** Android answers `request_focus()` later, with `MediaAction::FocusGained` or `MediaAction::FocusLost`. `has_focus()` is false until the answer arrives. A phone call refuses the request: stay paused and let the user try again.
- **Acknowledge a system pause.** A call or a navigation prompt sends `Pause`. Stop output and publish `Paused`. When the interruption ends, the session sends `Play` once.
- **Cancel on a user pause.** If the user pauses or opens another book during the interruption, call `cancel_resume()` so nothing restarts. Unplugged headphones, `Stop` and losing focus to another player cancel it too.
- **Lower the volume when asked.** `FocusDuck(true)` asks for quieter output, `FocusDuck(false)` restores it.
- **Publish the position on transport changes only:** start, pause, seek and rate. Android runs the lock-screen clock forward from the last published position. `set_metadata` and `set_skip_intervals` leave that clock alone, so update the chapter title or the cover whenever they change.
- **One session at a time.** A new `MediaControls` takes over the system controls. An older one no longer reaches Android.

The Media session page of `examples/android-gallery` runs this flow with a test tone.

### Play video and load thumbnails

Use `Player::file(path)` for a local MP4, draw it with `.video(&player, SurfaceFit::Fit)`, and call `player.play()` to start. Videos start muted; call `player.set_muted(false)` if you want their audio. `Thumbnails::request(path).at(seconds).start()` extracts a still without playing the clip.

Android uses the device's media codecs and uploads decoded frames through Hobel's CPU-backed video surface. Remote HTTP(S) media needs `android.permission.INTERNET`; the Android NDK extractor does not support custom request headers.

### Take a photo, pick photos, or request location

Call these methods from a user action:

```rust,no_run
# use hobel::{CaptureOptions, CaptureResult, FileHandlesResult, LocationRequest, Tx};
# struct Notes;
# fn capture(tx: &mut Tx) {
tx.capture_photo(CaptureOptions::new(), |result| {
    if let CaptureResult::Captured(photo) = result {
        println!("Captured {}", photo.name());
    }
});
# }
# fn pick(tx: &mut Tx) {
tx.pick_photos(true, |_notes: &mut Notes, result: FileHandlesResult, _tx| {
    if let Ok(Some(photos)) = result {
        println!("Picked {} photos", photos.len());
    }
});
# }
# fn locate(tx: &mut Tx) {
tx.request_location(LocationRequest::new(), |result| println!("{result:?}"));
# }
```

| API | Android | Web and desktop |
| --- | --- | --- |
| `capture_photo` | Opens the system camera. No `CAMERA` declaration is needed; if you already declare it, Hobel requests it before opening the camera. The returned JPEG is temporary: read or copy it while a `FileHandle` clone is alive. | Web opens an image input with a camera hint. The browser may offer a file picker instead. Desktop, iOS, and headless return `Unsupported`. |
| `pick_photos` | Opens Android 13+'s Photo Picker if available, or the image-filtered document picker otherwise. Needs no storage permissions. | Opens an image-filtered file chooser. Desktop requires Hobel's `native-file-dialog` feature. The result is `Ok(None)` on cancellation. |
| `request_location` | Uses Android's foreground location service, not Play Services. Defaults to approximate access; Android can also grant approximate access when the app requests `Fine`. | Web uses geolocation in a secure context (HTTPS or localhost). Desktop, iOS, and headless return `Unsupported`. |

Build with `scripts/android-app my-app --location` to declare both foreground location permissions. For a coarse-only app, use `--permission ACCESS_COARSE_LOCATION` instead. In a Gradle app, add `<uses-permission>` entries for those permissions outside `<application>`. The timeout applies while waiting for a fix, not while the person considers the permission prompt.

The packager and AAR both include the unexported capture provider. If you link the Kotlin sources and manifest yourself, register `dev.hobel.HobelCaptureProvider` inside `<application>` at `${applicationId}.hobel.capture` with `android:exported="false"` and `android:grantUriPermissions="true"`.

If you embed `HobelView` without subclassing `HobelActivity`, attach `HobelPermissions`, `HobelCapture`, and `HobelLocation` before constructing the view. Forward permission results to `HobelPermissions.deliver` and camera activity results to `HobelCapture.deliver`. Detach all three from `onDestroy`, before destroying the view.

### Watch connectivity and authenticate the device user

Build with `scripts/android-app my-app --connectivity --biometrics`, or add the permissions you need to your Gradle app's manifest outside `<application>`:

```xml
<uses-permission android:name="android.permission.ACCESS_NETWORK_STATE" />
<uses-permission android:name="android.permission.USE_BIOMETRIC" />
```

Read `hobel::connectivity::current()` for the default connection and hold a `hobel::connectivity::subscribe` handle for as long as you want change notifications. Without `ACCESS_NETWORK_STATE`, the transport stays `Unknown` and `online()` is `true`, so the app can still try requests. An online result does not guarantee that any specific server is reachable.

```rust,no_run
# use hobel::{BiometricPromptSpec, Tx};
# fn unlock(tx: &mut Tx) {
tx.authenticate_biometrics(
    BiometricPromptSpec::new().title("Unlock notes").allow_device_credential(true),
    |result| println!("{result:?}"),
);
# }
```

Authentication uses the system prompt on Android 9 and later. Android 10 and later can also accept the device's PIN, pattern, or password when you opt in. Check `hobel::biometrics::availability()` for biometrics alone, or call `spec.availability()` to check the methods that the prompt allows. Hobel never receives biometric data.

### Open app settings or control the display

- Call `tx.open_app_settings()` after a denied permission to give the person a way to change it. It returns `false` if Android couldn't open the settings page.
- Set `App::keep_awake(true)` to keep the screen on while that page is visible, or toggle it with `tx.set_keep_awake(on)`.
- Call `tx.set_screen_orientation(hobel::ScreenOrientation::Landscape)` to request landscape; reset with `Auto`. Use `tx.set_system_bars(hobel::SystemBarsMode::Immersive)` to hide the bars until the user swipes; reset with `Normal`.
- Hobel draws under the transparent status and navigation bars, and their icons follow the system's light or dark mode. If your page keeps its own palette, choose the icon colour: `tx.set_system_bars_appearance(SystemBarsAppearance::both(SystemBarIcons::Dark))` draws dark icons for a light page and `Light` draws white icons for a dark page. `SystemBarsAppearance::new(status, navigation)` sets each bar, and `SystemBarsAppearance::AUTO` follows the system again.
- The icon choice is separate from `set_system_bars` and survives rotation, immersive mode and activity recreation. A recreated activity starts your app again at its first page, with the old choice still applied. Set the choice for that page when the app starts. Android calls dark icons the *light* appearance (`APPEARANCE_LIGHT_STATUS_BARS`); Hobel names the icon colour. Other platforms record the request without applying it. The System bar icons page of `examples/android-gallery` shows every combination.

### Credentials, runtime permissions, and sharing

- **Credentials (`hobel::credentials::Credentials::system()`):** Backed by `dev.hobel.HobelCredentials` using Android Keystore (`AES/GCM/NoPadding`, 256-bit key alias `dev.hobel.credentials.v1`) and app-private `SharedPreferences` (`dev.hobel.credentials`), with no AndroidX dependency. Call off the UI thread as on desktop.
- **Runtime permissions (`hobel::android::permissions`):** `query(permission)` inspects the current `PermissionStatus` without prompting; `request(permission, reply)` queues a runtime prompt on `HobelPermissions`'s FIFO queue shared with `Recorder` and `hobel-notify`. Declare every requested permission in `AndroidManifest.xml` (for example with `--permission`).
- **App-local Kotlin helpers (`android/src`, `--kotlin-src`):** Place `.kt` files under `<crate>/android/src/` (or pass `--kotlin-src <dir>` to `scripts/android-app`) to compile custom Android services or Activity helpers alongside `dev.hobel.*` in the same Gradle-free `kotlinc` + `d8` build.

### Send or receive a share

```rust
# fn share(tx: &mut hobel::Tx, png: Vec<u8>) {
use hobel::{ShareFile, ShareRequest};
tx.share(ShareRequest::text("Sketch").file(ShareFile::from_bytes("sketch.png", "image/png", png)));
# }
```

Use `Tx::share_then` if you need the result. Android opens its chooser with read-only attachment URIs, backed by up to 512 cached files and 128 MiB. A later share clears files more than a day old. The web uses the browser's file-share support when available. Desktop and headless runs return `ShareResult::Unsupported`.

Run `scripts/android-app my-app --share-target` to appear in the Android chooser for `text/plain` and `image/*`. Repeat `--share-target application/pdf` to add another type. Handle the launch share and later shares with `App::on_receive_share(|state, content, tx| ...)`. Read `content.files()` on a worker or with `FileHandle::read`; copy the contents if you need to keep them after the URI grant expires. `FileHandle::name` is what the sending app calls the file. Hobel replaces slashes and control characters in it, as it does for picked files and folders, so joining it to one of your folders stays inside that folder.

In a custom activity, forward send intents to the default `HobelActivity` or use its share intent filters with the default host. AAR builds already declare `HobelCaptureProvider`, which also serves outgoing attachments.

### Open a sign-in browser

Build with `--scheme com.example.notes`, then open the provider's authorization URL from a press handler:

```rust
# fn sign_in(tx: &mut hobel::Tx, authorization_url: String) {
use hobel::{AuthSessionRequest, AuthSessionResult};
tx.open_auth_session(AuthSessionRequest::new(authorization_url, "com.example.notes"), |result| {
    if let AuthSessionResult::CallbackUrl(url) = result {
        // Verify the expected redirect and OAuth state before using the code.
        let _ = url;
    }
});
# }
```

Android opens a Custom Tab where available, or the default browser. A matching redirect goes to the session instead of `on_open_url`; returning without a redirect cancels. An app manages its own OAuth state, PKCE, and code exchange. Desktop (including macOS) and headless hosts return `Unsupported`.

On web, use `https` as the callback scheme for an HTTPS app. Your same-origin redirect page can call `window.opener.postMessage({ type: "hobel-auth", url: location.href }, location.origin)`. It can instead write the callback URL to `localStorage` at `hobel-auth:<state>`, with the same OAuth `state` in both URLs. Keep the popup open until the reply is sent; Hobel closes it on success. A blocked popup returns `Unsupported`. Avoid a `Cross-Origin-Opener-Policy` that separates the opener and popup: the browser can report the separated popup as closed.

### Pick a folder

Call `tx.pick_folder(options, |state, folder, tx| ...)`. `None` means it was cancelled or could not show. Call `FolderHandle::list_entries()` on a worker, then `FolderEntry::open_read()` for a file or `list_entries()` again on a child folder. Android retains the read grant where the provider allows it. Desktop uses a local folder; web has no folder picker.

### Run periodic background work

Build with `--background-jobs` and register `hobel::background::on_run(handle_job)` in the function passed to `hobel::android_main!`, before starting the UI. The system can start that entry function without a window to install the callback; do not rely on an activity there. A later activity startup invokes the entry again. The callback receives the job ID on a worker thread; do the work before returning.

Use `background::schedule(BackgroundTask { ... })` to add or replace a job. Set `interval_mins` to at least 15; Android can defer runs. Use `background::cancel(id)` to stop future runs. For a custom Gradle manifest, declare `dev.hobel.HobelJobService` with `android:exported="true"` and `android:permission="android.permission.BIND_JOB_SERVICE"`, set its `dev.hobel.lib_name` metadata to your shared library name, and declare `ACCESS_NETWORK_STATE` for network constraints or `RECEIVE_BOOT_COMPLETED` for persisted jobs.
