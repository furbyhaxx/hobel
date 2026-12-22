# Hobel Mobile Packaging (Android APK/AAB/AAR & iOS IPA/XCFramework)

Read this reference when configuring manifests, signing, building release APKs/AABs, embedding the Android AAR in Gradle, or bundling iOS `.app`/`.ipa`/XCFramework artifacts.

## Android packaging with hobel-cli

Only declared Gradle dependencies need Gradle. The standard packager uses the SDK tools directly. Prerequisites include JDK 17+, Kotlin CLI (`kotlinc`), Python 3.10+, Android SDK (`ANDROID_HOME`, platform 35+, build-tools 36.0.0, NDK 28+), and Rust targets (`aarch64-linux-android`, `x86_64-linux-android`). Verify with `hobel doctor --android`.

```sh
hobel run -d android                                         # build, install, launch, stream logcat
hobel run -d <serial>                                        # target a specific ADB device
hobel logs -d <serial>                                       # stream Hobel logcat tag
hobel build apk --abi all --release --build-name 1.0.1 --build-number 2
hobel build aab --abi all --release --build-name 1.0.1 --build-number 2
```

- `--abi all` packages `arm64-v8a` and `x86_64` (`armeabi-v7a` is unsupported). Release builds strip `.so` files, check `JNI_OnLoad`/symbols, and apply 16 KiB alignment.
- **Signing:** local builds default to `~/.android/debug.keystore`. For release distribution, set `HOBEL_ANDROID_KS`, `HOBEL_ANDROID_KS_ALIAS`, `HOBEL_ANDROID_KS_PASS` (and optional `HOBEL_ANDROID_KEY_PASS`).
- **Custom `AndroidManifest.xml`:** place beside `Cargo.toml` (with sibling `res/`). Keep `android:windowSoftInputMode="adjustNothing"`, `android:enableOnBackInvokedCallback="true"` on `<application>`, and preserve the Rust app across rotation/split-screen/theme/font changes via:
  ```xml
  android:configChanges="orientation|keyboardHidden|keyboard|screenSize|smallestScreenSize|locale|layoutDirection|fontScale|screenLayout|density|uiMode"
  ```
- **Translucent overlays:** pass `WindowOptions { transparent: true, .. }` and configure translucent Activity/Window flags (`PixelFormat.TRANSLUCENT`).

## Embedding Hobel in a Gradle Android app (AAR)

```sh
gradle -p crates/hobel/android assembleRelease
# Output: crates/hobel/android/build/outputs/aar/hobel-android-release.aar
```

Copy the AAR into `libs/`, add `org.jetbrains.kotlin:kotlin-stdlib`, place Cargo-built `lib<name>.so` under `src/main/jniLibs/<abi>/`, and build the AAR from the **exact same Hobel revision** as the Rust crate. If hosting `HobelView` in a custom `Activity`, forward lifecycle callbacks (`onStart`, `onResume`, `onPause`, `onStop`, `onDestroy`, `onTrimMemory`, `onLowMemory`, `onHostConfigurationChanged`), permissions (`HobelPermissions`), document/camera/location results, and deep links (`handleOpenUrl`).

## iOS bundling and embedding

Only declared Gradle dependencies need Gradle. The standard packager uses the SDK tools directly. Prerequisites include macOS with Xcode + iOS SDK (`aarch64-apple-ios`, `aarch64-apple-ios-sim`). Verify with `hobel doctor --ios`.

```sh
hobel run -d ios
hobel build ios --release
hobel build ipa --release
# Inside a Hobel checkout:
scripts/ios-app examples/ios-hello --target sim --install
scripts/ios-lib examples/ios-hello       # produces target/ios/HobelView.xcframework
```

- `scripts/ios-app` sets `CADisableMinimumFrameDurationOnPhone` for 120 Hz ProMotion and emits `PrivacyInfo.xcprivacy`.
- Standalone apps use `hobel::run` / `App::run`; embedded UIKit/SwiftUI views use `hobel::ios::view` / `ios/HobelView/` Swift package over `CAMetalLayer` + `CADisplayLink`.
- iOS supports `Cx::safe_area()`, `system_dark()`, `system_text_scale()`, `accent()`, VoiceOver (`UIAccessibilityElement`), status-bar scroll-to-top, haptics, `UIDocumentPickerViewController`, and universal links (`App::on_open_url`).
- Note current iOS gaps: `hobel-media` and `hobel-notify` are stubbed (`B-0003`), and iOS `UITextInput` handles/loupe/floating cursor polish is in progress (`PLAN-0008`).

## Android debug sessions

The CLI checks the signed APK digest against the installed base APK, reinstalls when necessary and verifies the digest before launch. Keep USB debugging enabled. Root access is unnecessary. Use `hobel inspect --device android:<serial> --snapshot` with the same inspector token. Ctrl-C removes the session’s own reverse mapping. Set `HOBEL_ANDROID_UNOPTIMIZED_DEV=1` to trade runtime speed for faster initial builds.

On x86_64 Android, Vulkan debug object names are disabled because the emulator driver can crash when a texture receives a label. Validation remains available.

## Pencil input

UIKit identifies Apple Pencil contacts as `TouchTool::Stylus` with a 4-point drag threshold. Read `Drag::touch` or `PointerEvent::touch` for force, tilt from perpendicular and clockwise orientation from screen up. Synthetic cancellation carries no sample.

## Live edits in debug apps

Register `AppHandle::watch_dev_reload` on ready. Configure `[run]` tokens, reload_assets
and literals as in `examples/mobile-lab`. Use `hobel run -d <serial>` with USB debugging
or `hobel run -d simulator` on a Mac. Keep the CLI attached. Android uses an ephemeral
adb reverse port and the protected debug alias. Set a random 64-character hex
`HOBEL_INSPECT_TOKEN` to enable the inspector alongside reload. Rerun for structural
edits. Physical iPhone USB reload requires a separate paired bridge. Release apps skip
reload. On Android and iOS Simulator, keep registered Rust files under the directory
containing `Hobel.toml` and wait for launch before editing them. If a registered source
changes during packaging, rerun `hobel run` to establish a fresh baseline. Windows builds need Kotlin and the JDK on PATH and ANDROID_HOME set.

### Dependency packaging

Declare individual `swift_src` files and `frameworks` in
`[package.metadata.hobel.ios]`. The Apple SDK compiles the bridges together.
Use `[package.metadata.hobel.ios.plist]` for additional string values.
Generated keys cannot be replaced. Look for `hob-assets/manifest.json`
inside the iOS app bundle or in `Contents/Resources` on macOS.
