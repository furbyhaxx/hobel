# iOS

Hobel runs natively on iOS with a UIKit shell (`crates/hobel/src/platform/ios/`) that hosts a `CAMetalLayer`-backed `HobelView` over `hobel::embed::LayerHost` and paces frames with `CADisplayLink`.

Android launcher actions, home widgets and alarms (`app_shortcuts`, `home_widgets`, `alarms`) report `Unsupported` on iOS.

## Architecture

- **`HobelView` (`crates/hobel/src/platform/ios/view.rs`)**:
  - Dynamically registered `UIView` subclass whose `+layerClass` returns `CAMetalLayer`.
  - Paced by a main-run-loop `CADisplayLink` (requesting 120 Hz on ProMotion via `CAFrameRateRange` on iOS 15+).
  - Forwards multi-touch `UITouch` streams (`touchesBegan` / `Moved` / `Ended` / `Cancelled`) to the runtime. Apple Pencil uses the 4-point pen threshold and reports force, tilt and orientation through `Drag::touch` and `PointerEvent::touch`. Synthetic lifecycle cancellation has no device sample.
  - Forwards `safeAreaInsetsDidChange` (`UIEdgeInsets` `top, left, bottom, right` mapped to Hobel's `[top, right, bottom, left]`) into `Cx::safe_area()`.
  - Follows `traitCollectionDidChange:` (`UIUserInterfaceStyle` and `preferredContentSizeCategory`) and `tintColorDidChange` (`UIView.tintColor`) into `Cx::system_dark()`, `Cx::system_text_scale()`, and `Cx::accent()`.
  - Observes `UIApplication` foreground/background/active/terminate/memory-warning notifications plus `UIAccessibilityReduceMotionStatusDidChangeNotification` and `UIContentSizeCategoryDidChangeNotification`, wiring `App::on_visibility`, `App::on_focus`, `App::on_rest`, `App::on_memory_warning`, `App::on_close`, and `App::on_quit`, trimming caches/atlases on background and memory warnings, and pausing `CADisplayLink` before Metal forbids drawables.
  - Hosts a transparent `scrollsToTop` sentinel `UIScrollView` so tapping the status bar glides the focused or primary vertical scrollable list back to the top (`Runtime::scroll_to_top`).
- Exposes Hobel's AccessKit tree to VoiceOver, Switch Control, and Voice Control via `UIAccessibilityElement`s (`crates/hobel/src/a11y/ios.rs` + `crates/hobel/src/platform/ios/accessibility.rs`) with 100 ms scroll-throttled updates, custom actions, adjustable increment/decrement, three-finger page scrolling, escape dismissal, and `UIAccessibilityPostNotification` announcements.
- **State machine (`crates/hobel/src/platform/ios/machine.rs`)**:
  - Pure `hobel::machine` state machine covering surface attachment, zero-size layout guards, rotation/resize, foreground/background trips, idle `CADisplayLink` pausing (0% CPU at rest), `Attempt`-checked timed wakes over `main_queue::on_main_after`, safe-area/keyboard insets, appearance changes, and touch cancellation.
  - Compiles and runs unit tests on every host target (Windows, Linux, macOS).
- **Entry points**:
  - **Standalone (`hobel::run` / `App::run`)**: `crates/hobel/src/platform/ios/host.rs` registers `HobelIosAppDelegate` and `HobelIosSceneDelegate` and launches `UIApplicationMain` with a full-screen `UIWindow` hosting `HobelView`.
  - **Embedded UIKit / SwiftUI (`hobel::ios::view` / `hobel::ios::view_app`)**: returns an owned `UIView *` (`HobelView *`) plus C FFI helpers (`hobel_ios_view_wake`, `hobel_ios_view_pause`, `hobel_ios_view_resume`, `hobel_ios_view_set_keyboard_inset`, `hobel_ios_view_destroy`, `hobel_ios_open_url`), wrapped by the Swift package at `ios/HobelView/`.
- **Links, URL schemes, and document pickers**:
  - **Outgoing links**: `Tx::open_url` / `Tx::open_url_then` validate `http:`, `https:`, and `mailto:` URLs and open them via `UIApplication.sharedApplication.openURL:options:completionHandler:`.
  - **Incoming URL schemes & universal links**: `HobelIosAppDelegate` (`application:openURL:options:`, `application:continueUserActivity:restorationHandler:`), `HobelIosSceneDelegate` (`scene:willConnectToSession:options:`, `scene:openURLContexts:`, `scene:continueUserActivity:`), `[HobelView handleOpenURL:]`, `hobel::ios::handle_open_url`, `hobel_ios_open_url`, and `HobelViewHandle.openURL(_:)` all deliver into `App::on_open_url`.
  - **Document pickers**: `Tx::open_file`, `Tx::open_files`, `Tx::open_folder`, `Tx::save_file`, `Tx::pick_file`, `Tx::pick_files`, and `Tx::pick_save_file` present `UIDocumentPickerViewController` with `UTType` filter mapping and security-scoped URL access (`startAccessingSecurityScopedResource` / `stopAccessingSecurityScopedResource`).
- **Shared Apple infrastructure**:
  - `hobel-core::main_queue` provides `on_main_after` (`dispatch_after_f`) for timed main-queue wakes on Apple targets.
  - `hobel-text` shares CoreFoundation name collation (`CFStringCompareWithOptionsAndLocale`), Apple system font fallback tables, CoreText UI font resolution (`System Font`, `.SF UI`, `.SF UI Mono`), non-PingFang CJK fallback via CoreText's cascade list, and Core Text colour emoji rasterization for iOS `emjc` `sbix` strikes.
  - `hobel-gpu` exposes `with_layer` and `native` on both macOS and iOS.

## Prerequisites

- macOS with Xcode and the iOS SDK (`xcodebuild`, `codesign`, `xcrun simctl`).
- Rust iOS targets:
  ```sh
  rustup target add aarch64-apple-ios aarch64-apple-ios-sim
  # Optional Intel simulator target for --universal-sim:
  rustup target add x86_64-apple-ios-sim
  ```

## Bundling a standalone app (`scripts/ios-app`)

`scripts/ios-app` builds a Hobel binary for iOS, assembles an `.app` bundle with `Info.plist` (including `CADisableMinimumFrameDurationOnPhone` for 120 Hz ProMotion) and `PrivacyInfo.xcprivacy`, optionally compiles or scales an app icon (`--icon`), signs the bundle (`--sign`), and optionally packages a `.ipa` (`--ipa`).

Build and launch `examples/ios-hello` on the booted iOS Simulator:

```sh
scripts/ios-app examples/ios-hello --target sim --install
```

Build a release simulator bundle and `.ipa` with a PNG icon:

```sh
scripts/ios-app examples/ios-hello \
  --target sim \
  --release \
  --name HobelHello \
  --bundle-id dev.hobel.hello \
  --icon path/to/AppIcon-1024.png \
  --ipa
```

Build and sign for a physical iOS device:

```sh
scripts/ios-app examples/ios-hello \
  --target device \
  --release \
  --bundle-id com.example.hobelhello \
  --sign "Apple Development: Your Name (TEAMID)" \
  --provisioning-profile path/to/dev.mobileprovision \
  --entitlements path/to/entitlements.plist \
  --ipa
```

Run `scripts/ios-app --help` for the full flag list (including `--binary`, `--info-plist`, `--privacy-manifest`, `--no-sign`, and `--deployment-target`).

## Inspect a running debug app

Install the debug app in a booted simulator. Set `app_id` to its bundle ID, then launch it with a fresh token:

```sh
export HOBEL_INSPECT_TOKEN="$(openssl rand -hex 24)"
SIMCTL_CHILD_HOBEL_INSPECT_PORT=19847 \
SIMCTL_CHILD_HOBEL_INSPECT_TOKEN="$HOBEL_INSPECT_TOKEN" \
  xcrun simctl launch --terminate-running-process booted "$app_id"
hobel inspect -d ios-simulator --snapshot
```

On a USB-connected device, set `HOBEL_INSPECT_PORT=19847` and `HOBEL_INSPECT_TOKEN` to the same token in the Xcode Run scheme. Then use `-d ios:<udid>` with `iproxy` or `pymobiledevice3` installed on the host. Attach with `--port` if you chose a non-default port.

Use your app's element keys from `--snapshot` to drive it and capture its rendered frames:

```sh
hobel inspect -d ios-simulator --screenshot before.png
hobel inspect -d ios-simulator --tap editor --type 'Field notes' --settle --screenshot after.png
hobel inspect -d ios-simulator --swipe 180,550,180,160 --burst scroll.png --frames 12 --duration-ms 300
hobel inspect -d ios-simulator --script flow.json
```

Coordinates are in logical points. For individual PNGs and a timing manifest, pass a directory to `--burst` instead of a `.png` path. Use `hobel screenshot -d ios-simulator -o before.png` for a one-shot live capture.

A script runs all steps on one connection. For example, save this as `flow.json`:

```json
[
  {"type":"tap","target":"key:editor"},
  {"type":"type","text":"Field notes"},
  {"type":"settle"},
  {"type":"screenshot","out":"editor.png"}
]
```

## Building an XCFramework (`scripts/ios-lib`)

`scripts/ios-lib` compiles a `staticlib` Hobel crate for iOS device and/or Simulator, stages public C headers plus a `module.modulemap`, and packages them with `xcodebuild -create-xcframework`.

Build both device (`aarch64-apple-ios`) and Apple Silicon Simulator (`aarch64-apple-ios-sim`) slices in release mode:

```sh
scripts/ios-lib examples/ios-hello
# Output: target/ios/HobelView.xcframework
```

Build directly into the local Swift package directory for Simulator development (add `--universal-sim` to include `x86_64-apple-ios-sim` via `lipo`):

```sh
scripts/ios-lib examples/ios-hello --target sim --debug --out ios/HobelView
# Output: ios/HobelView/HobelView.xcframework
```

Run `scripts/ios-lib --help` for all options (`--target all|sim|device|sim-x86_64`, `--headers`, `--name`, `--features`, `--deployment-target`).

## Embedding with the `ios/HobelView` Swift package

`ios/HobelView/Package.swift` provides a ready-to-use Swift package (`HobelView`, iOS 15+) wrapping `CHobelView` (`Sources/CHobelView/include/HobelView.h`) and the Apple frameworks required by Hobel (`UIKit`, `GameController`, `QuartzCore`, `Metal`, `CoreText`, `CoreGraphics`, `CoreFoundation`).

When `ios/HobelView/HobelView.xcframework` is present (generated by `scripts/ios-lib --out ios/HobelView`), `Package.swift` automatically attaches it as a `binaryTarget` for iOS builds. If your Xcode project links its own Rust static library or XCFramework directly, `ios/HobelView` still compiles against `CHobelView` with no binary artifact required inside `ios/HobelView/`.

### 1. Export a C view factory from Rust

Compile your crate with `crate-type = ["staticlib", "rlib"]` and export a `#[unsafe(no_mangle)]` constructor returning `hobel::ios::view` or `hobel::ios::view_app`:

```rust,ignore
#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn my_app_create_view() -> *mut std::ffi::c_void {
    hobel::ios::view_app(app())
}
```

### 2. Add `ios/HobelView` to your Xcode project or `Package.swift`

Add the local package at `ios/HobelView` (in Xcode: **File -> Add Package Dependencies -> Add Local...**), then build the XCFramework into it:

```sh
scripts/ios-lib path/to/your-crate --out ios/HobelView
```

Declare your app's factory function in your bridging header (or include it in `--headers` when running `scripts/ios-lib`):

```c
void *my_app_create_view(void);
```

### 3. Embed in SwiftUI (`HobelHostView`)

`HobelHostView` automatically observes `scenePhase` (pausing Metal rendering in `.background` and resuming on `.active`) and forwards UIKit keyboard frame notifications into `Cx::keyboard_inset()`:

```swift
import HobelView
import SwiftUI

struct ContentView: View {
    private let handle = HobelViewHandle()

    var body: some View {
        HobelHostView(factory: { my_app_create_view() }, handle: handle)
            .ignoresSafeArea()
    }
}
```

Call `handle.wake()` from any thread whenever Swift updates state shared with Rust.

### 4. Embed in UIKit (`HobelViewController`)

```swift
import HobelView
import UIKit

let controller = HobelViewController(factory: { my_app_create_view() })
```

`HobelViewController` pauses rendering on `viewDidDisappear`, resumes on `viewWillAppear`, and forwards keyboard overlap in screen coordinates into `Cx::keyboard_inset()`.

### Ownership notes

- `hobel::ios::view` / `view_app` returns a `+1` retained `HobelView *` (`UIView *`).
- `HobelHostView` and `HobelViewController` transfer that `+1` reference to ARC via `Unmanaged<UIView>.fromOpaque(raw).takeRetainedValue()`. When ARC deallocates the view, `HobelView`'s Objective-C `dealloc` automatically invalidates the `CADisplayLink` and tears down the `LayerHost`.
- Only call `hobel_ios_view_destroy` from raw unmanaged C/Objective-C callers that did not hand ownership to ARC.

## Staying mobile-ready

- Pad full-screen roots with `Cx::safe_area()` and reserve `bottom.max(cx.keyboard_inset())` for soft keyboards.
- Keep touch targets at least 44 pt (a control that must be drawn smaller can take them with `El::hit_outset`) and provide touch paths for every keyboard shortcut.
- Use `Cx::has_hardware_keyboard()` for shortcut hints. Hobel checks `GCKeyboard.coalesced` on attach and foregrounding, then updates the view on keyboard connection and disconnection.
- Gate desktop-only APIs (system tray, global shortcuts, native desktop file dialogs) behind `cfg`.

## Continuous integration

`.github/workflows/ios.yml` runs on `macos-15` for pull requests and `dev` pushes touching core crates (`hobel`, `hobel-core`, `hobel-gpu`, `hobel-image`, `hobel-text`), `examples/ios-hello`, `ios/`, `scripts/ios-*`, or `Cargo.*` (plus `workflow_dispatch`):

- Checks `aarch64-apple-ios` across the core crates and `examples/ios-hello`.
- Runs `swift test` in `ios/HobelView`.
- Builds `HobelView.xcframework` for `aarch64-apple-ios-sim` via `scripts/ios-lib` and builds `ios/HobelView` for `generic/platform=iOS Simulator` with `xcodebuild`.
- Bundles `ios-hello.app` and `ios-hello.ipa` for `aarch64-apple-ios-sim` via `scripts/ios-app`.

## Follow-up slices

- `UITextInput` / soft keyboard integration on Hobel's `Ime` seam.
- `UIPasteboard` clipboard integration and `UIFeedbackGenerator` haptics dispatch.
- Display-link target timestamp pacing in `LayerHost::frame`.
