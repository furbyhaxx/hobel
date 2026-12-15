---
document:
  type: "research"
  id: "RES-hobel-vs-flutter-mobile-android"
  title: "Hobel vs Flutter: Mobile & Android Features, Widgets, Capabilities, UX, and UI"
  description: "Source-verified comparison of Hobel (current dev checkout) against Flutter 3.50 (Nov 2026) on Android and mobile architecture, widgets, capabilities, UX, and UI."
  status: "published"
  revision: 1
  created_at: "2026-12-13T17:03:13+01:00"
  updated_at: "2026-12-13T17:03:13+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Initial source-verified comparison of Hobel vs Flutter 3.50 on Android and mobile"
      changes: ["Created full comparison across Android platform capabilities, widgets, UX/UI, rendering, accessibility, and DX"]
---

# Hobel vs Flutter: Mobile & Android Comparison (December 2026)

## Scope and methodology

- **Hobel**: audited directly against this repository (`crates/hobel`, `crates/hobel-kit`, `crates/hobel-fluent`, `crates/hobel-motion`, `crates/hobel-gpu`, `crates/hobel-media`, `crates/hobel-text`, `crates/hobel-edit`, `crates/hobel-spell`, `crates/hobel-notify`, `crates/hobel-fx`, `crates/hobel-light`, `crates/hobel-i18n`, `crates/hobel-cli`, `vendor/accesskit_android`, `ANDROID.md`, `IOS.md`, `PLAN.md`, and `.project/`).
- **Flutter**: checked against **Flutter 3.50.1 / Dart 3.14.0** (released November 2026), official Flutter documentation (`docs.flutter.dev`), `flutter/packages`, and verified on **2026-12-13**.
- This is a **source and documentation comparison**, not a live device benchmark. Claims not observed in code or primary docs are explicitly marked `[INFERENCE]`.

---

## Executive summary

Hobel's Android stack is far beyond a prototype: it runs a dedicated AndroidX-free Kotlin host (`HobelActivity` + `HobelView`) over `ANativeWindow` with `Choreographer` pacing, Vulkan-first rendering with precompiled SPIR-V + persistent `PipelineCache`, off-UI-thread GPU submission (`PresentWorker`), selective `VK_KHR_incremental_present`, a full `InputConnection` IME bridge with native selection handles and magnifier, AccessKit TalkBack support, predictive back, and surprisingly deep Android OS integrations out of the box (Direct Boot alarm clocks, app shortcuts, home screen `RemoteViews` widgets, `JobScheduler` background work, AAudio playback/recording, Camera2 live capture, biometrics, Android Keystore credentials, SAF document/folder pickers, Custom Tabs auth, and share target/sender).

Flutter 3.50 remains substantially ahead in **ecosystem breadth, mobile design-system completeness, native view embedding, mobile hot reload/DevTools, process state restoration, and specialized mobile UX/hardware polish** (Material 3 / Material 3 Expressive & Cupertino standalone packages, Slivers/mixed viewports, HCPP native Android `PlatformView` compositing for Maps/WebView, `RestorationManager`, foldable `DisplayFeature` support, autofill, system spellcheck, sub-second JIT hot reload on physical phones, `JNIgen`/`FFIgen` direct interop, and 1M+ Play Store apps backed by `pub.dev`).

Where Hobel genuinely differentiates or beats Flutter on mobile:
- **Zero-rebuild analytic motion & 120 Hz live bindings**: `Spring(duration, bounce)`, `Live<T>`, `Tx::live_only()`, and analytic GPU springs keep gesture-tracked motion off view rebuilds without Flutter's `AnimationController` boilerplate.
- **Analytic SDF rendering + rich developer/knowledge-work widgets**: 128-byte uber-quad SDF rendering (vs Impeller's mobile 4x MSAA default), `hobel-fx`/`hobel-light` shaders, plus first-party streaming Markdown, 80-language syntax highlighting, KaTeX math, 17 native Mermaid diagrams, virtualized diff/tree/table, and Wear OS round-screen scaffolding (`WearScaffold` + rotary crown).
- **Gradle-free Android packaging & zero AndroidX**: `hobel build apk/aab` builds straight with `kotlinc` + `d8` + `aapt2` + NDK clang, with an optional Gradle AAR.
- **First-party Android system features Flutter delegates to third-party plugins**: Direct Boot `AlarmManager` alarm clocks, home screen `RemoteViews` widgets, app shortcuts, Keystore credentials, `MediaSession` foreground service, and `JobScheduler` background tasks ship built-in.
- **Deterministic headless verification**: `--snap`, `--tree`, `--script`, `--trace`, `TestApp::{phone, tablet, watch}`, and `hobel-ref` CPU oracle.

---

## 1. Architecture, Rendering & Performance on Android

| Dimension | Hobel (current checkout) | Flutter 3.50 (Nov 2026) | Advantage |
| --- | --- | --- | --- |
| **Language & runtime** | Rust 2024 (AOT native `.so`, no GC, `#![forbid(unsafe_code)]` in core crates) + thin AndroidX-free Kotlin host (`HobelActivity`/`HobelView`) | Dart 3.14 (JIT in debug, AOT in release, generational GC) + C++ engine (`libflutter.so`) + Java/Kotlin embedder | Tie (Rust raw perf/memory predictability vs Dart GC/JIT ergonomics) |
| **Host & event loop** | Native `SurfaceView` + `Choreographer` driving `LayerHost` over `ANativeWindow` via JNI (`RegisterNatives`); no `winit` event loop at runtime | `FlutterActivity` / `FlutterFragment` / `FlutterView` (`SurfaceView` or `TextureView`) + `Choreographer`; supports `add-to-app` and multiple engines | **Flutter** (multi-engine add-to-app maturity) |
| **Threading model** | Single UI thread for commit/layout/motion/paint; off-UI-thread `PresentWorker` (`THREAD_PRIORITY_DISPLAY`) for GPU finish/submit/present; background pools for tasks/media/images. Dedicated render thread is **Target** (`PLAN.md` §3) | Merged platform + Dart UI thread (since 3.29) + separate **Raster thread** + IO thread | **Flutter** (separate raster thread insulates GPU encoding more completely) |
| **GPU backends** | `wgpu` Vulkan first, automatic GLES fallback (`downlevel_defaults` for 16 KiB UBOs); Adreno-safe compact shaders (`variant_android.rs`); lazy `COPY_SRC` to keep UBWC/AFBC active | **Impeller** Vulkan default (API 29+), automatic Impeller-GLES fallback (100% of supported Android devices); automatic PowerVR Vulkan->GLES fallback | **Flutter** (battle-tested across Mali/Adreno/PowerVR fleet) |
| **Anti-aliasing & shaders** | Analytic SDF uber-quad (128-byte `Instance`), dual-filter backdrop blur with `El::backdrop_group`, `hobel-fx` / `hobel-light` SDF lighting/glass, `El::shader` custom WGSL with `check_shader!` build-time validation and `ShaderParams` | Impeller 4x MSAA on mobile (SDF renderer default on desktop, off on mobile); `FragmentProgram` / `ImageFilter.shader` GLSL; Flutter GPU (preview) | **Hobel** (analytic SDF edge sharpness on mobile) |
| **Shader startup / jank** | Build-time precompiled SPIR-V (`PASSTHROUGH_SHADERS`) + persistent on-disk `wgpu::PipelineCache` + Classic R8 atlas on frame 1 | Impeller compiles all shaders offline (`impellerc`) into binary blob; zero runtime shader compilation; background GL setup in 3.50 | **Flutter** (zero runtime pipeline compile across all draw types) |
| **High refresh rate (90/120 Hz)** | `Surface.setFrameRate(maxRate, ...)` on API 30+; `Choreographer` timestamps drive `FrameClock` | Automatic display refresh pacing via `Choreographer` (90/120 Hz on supported Android devices) | **Parity** |
| **Partial damage & idle battery** | Zero frames at rest; selective `VK_KHR_incremental_present` for `<15%` pixel damage (`ANDROID_PARTIAL_DAMAGE_MAX_SHARE`), single TBDR pass otherwise | Zero frames at rest; partial repaint/damage support on supported backends | **Parity** |
| **Wide gamut / HDR on Android** | `App::wide_color(true)` enables Display P3 on supported API 26+ screens and Vulkan `Rgba16Float` surfaces with sRGB fallback | Impeller supports wide-gamut / P3 rendering pipeline (though Android wide-gamut adoption still lags iOS) | **Parity** |
| **ABI coverage** | `arm64-v8a` and `x86_64` only (`armeabi-v7a` unsupported); `minSdk = 26` (Android 8.0) | `arm64-v8a`, `armeabi-v7a`, `x86_64`; default `minSdk = 24` (Android 7.0) | **Flutter** (broader low-end/32-bit Android reach) |
| **Build & packaging** | Gradle-free `hobel build apk/aab` (`kotlinc` + `d8` + `aapt2` + NDK clang, 16 KiB aligned, stripped `.so`) + optional Gradle AAR (`crates/hobel/android`) | Gradle 9.5 + AGP 9.3.1 (Built-in Kotlin), flavors, deferred components, Play Integrity/obfuscation tooling | **Context-dependent** (Hobel is dramatically faster/leaner without Gradle; Flutter integrates with every Android Gradle SDK/Firebase/Play plugin) |

---

## 2. Mobile UX, Input, Gestures & System Ergonomics

| Area | Hobel | Flutter 3.50 | Gap / Assessment |
| --- | --- | --- | --- |
| **Gesture arbitration** | `GestureArena` (`runtime/input/arena.rs`) arbitrates `Tap`, `DoubleTap`, `LongPress`, `Drag(Axis)`, `Scroll(Axis)`, `TextSelect`, `PinchRotate` per pointer; batched historical touch samples (`nativeTouchBatch`) | Mature `GestureArenaManager` + `GestureDetector` / `RawGestureDetector` / `Listener` + `Draggable` / `LongPressDraggable` / `InteractiveViewer`, battle-tested across deeply nested scroll/pager/drawer trees | **Flutter** (maturity & edge-case coverage, though Hobel closed the core architecture gap with `GestureArena`) |
| **Scroll physics & overscroll** | iOS-style rubber-band overscroll (`0.55` curve + critically damped rebound + `IOS_NORMAL` decay) on **all** platforms including Android; no Android Material stretch or glow `EdgeEffect` | Automatic platform adaptation: Android gets `ClampingScrollPhysics` + `StretchingOverscrollIndicator` (Material 3 stretch) or `GlowingOverscrollIndicator`; iOS gets `BouncingScrollPhysics` + stacked fling momentum + status-bar tap-to-top | **Flutter** (Android overscroll looks/feels native; Hobel feels iOS-like on Android) |
| **Touch / mouse / stylus / Wear** | Multi-touch (32 pointers), mouse hover/wheel/right-click, pen hover, Wear OS `SOURCE_ROTARY_ENCODER` crown scrolling. **No pen pressure or tilt** exposed on Android | Full `PointerEvent` exposing `PointerDeviceKind` (`touch`, `mouse`, `stylus`, `invertedStylus`, `trackpad`), `pressure`, `tilt`, `orientation`, `distance`; stylus handwriting/Scribble support | **Flutter** (full stylus telemetry; Hobel wins on built-in Wear OS rotary + `WearScaffold`) |
| **Safe areas, edge-to-edge & system bars** | Edge-to-edge by default (`HobelActivity`), transparent status/nav bars with auto light/dark icons, `Cx::safe_area()` (bars + cutouts), `Tx::set_system_bars(Normal/Hidden/Immersive)` | Edge-to-edge default (Android 15+), `SafeArea` + `MediaQuery.{padding, viewPadding, viewInsets}`, `SystemChrome.setSystemUIOverlayStyle` / `setEnabledSystemUIMode` | **Parity** |
| **Soft keyboard & animated insets** | `Cx::keyboard_inset()` separate from safe area; `WindowInsetsAnimation.Callback` (`HobelImeAnimation.kt`, API 30+) streams per-frame keyboard animation; automatic keyboard avoidance (`avoid_keyboard`) | `MediaQuery.viewInsets.bottom` + `Scaffold.resizeToAvoidBottomInset`; Android 11+ animated insets supported, though keeping bottom safe-area + IME transitions flicker-free often requires care or helper packages | **Hobel** (clean separation of `safe_area` vs `keyboard_inset` and built-in `WindowInsetsAnimation` + automatic avoidance) |
| **Predictive back (Android 14+)** | Full API 34+ `OnBackAnimationCallback` (`HobelActivity.kt` + `Cx::predictive_back` live channels + `Navigator` integration + text toolbar dismissal priority) | Full predictive back via `PopScope` + `PredictiveBackPageTransitionsBuilder` (enabled by default in Material routes) | **Parity** |
| **Foldables & large screens** | Live resize across split-screen/freeform/rotation without Activity recreation (`configChanges`); **no `WindowLayoutInfo` / `FoldingFeature` / hinge posture API**; no built-in `WindowSizeClass` | `MediaQuery.displayFeatures` exposes `DisplayFeature` (`hinge`, `fold`, `cutout`, `DisplayFeatureState.postureHalfOpened`); `TwoPane` / adaptive navigation guides; ChromeOS support | **Flutter** (foldable hinge & posture awareness) |
| **Android IME & text editing** | Custom `HobelInputConnection` (surrogate-pair safe UTF-16 `ImeWindow`, surrounding text, preedit/composition, `InputMode` keyboard types, editor actions, secure fields); native `PopupWindow` 48 dp handles, native `android.widget.Magnifier`, native `ActionMode.TYPE_FLOATING` Cut/Copy/Paste toolbar | Full `TextInputConnection` + `EditableText` + native Android `Magnifier` + selection handles + floating context menu + `TextInputType.numberWithOptions(password: true)` (3.50) + soft hyphens (`Hyphens`) + inline `WidgetSpan` + rich IME `commitContent` (GIFs/stickers via `contentInsertionConfiguration`) | **Flutter** (richer IME edge features: `commitContent`, `WidgetSpan`, autofill, spellcheck) |
| **Autofill & system spellcheck** | **Autofill missing on Android** (`El::autofill` only wired on web); **Android spellcheck is stubbed** (`hobel-spell` uses Hunspell with no bundled dicts and no `TextServicesManager`) | Full Android `AutofillGroup` / `AutofillHints` (including `emailOTPCode` in 3.50); native Android `SpellCheckService` (`spellCheckConfiguration`) | **Flutter** (major gap in Hobel for forms/auth/writing apps) |
| **Process-death state restoration** | **Missing** (`onSaveInstanceState` not wired; planned in `PLAN-0008` Slice 2) | Built-in `RestorationManager` / `RestorationMixin` / `RestorableProperty` / restorable `Navigator` & `go_router` routes + `TextField` / `ScrollView` `restorationId` | **Flutter** (critical for real-world Android multitasking) |
| **System preferences & Material You** | Live `Cx::system_dark()`, `system_reduced_motion()`, `system_increased_contrast()`, `system_text_scale()`, and `Cx::accent()` (reads Android 12+ `system_accent1_600/200`) | `MediaQuery` (`platformBrightness`, `reduceMotion`, `highContrast`, `textScaler`, `boldText`, `accessibleNavigation`, `invertColors`); full Material You dynamic `ColorScheme` tonal palettes via `dynamic_color` package | **Flutter** (full MD3 tonal palette vs Hobel's single accent color) |
| **Accessibility (TalkBack)** | AccessKit + vendored `accesskit_android` patch (`isClickable` for UiAutomator/Espresso/Scanner), Chromium-style `screenReaderFocusable` grouping, 100 ms scroll throttle, `Tx::announce` live regions, `TestApp::a11y_issues` touch-target audit | Mature `Semantics` tree (`MergeSemantics`, `ExcludeSemantics`, `BlockSemantics`, `SemanticsRole` mapped to native Android classes in 3.47/3.50), `showSemanticsDebugger`, `meetsGuideline` contrast/tap-target test matchers | **Flutter** (more mature semantic composition & automated contrast/target matchers; Hobel's AccessKit Android bridge is solid and unusual for Rust) |
| **iOS parity (mobile secondary note)** | `HobelView` (`CAMetalLayer` + 120 Hz `CADisplayLink` + VoiceOver + `UITextInput` base), but selection handles/loupe/floating cursor/autofill (`PLAN-0008`) and `hobel-media`/`hobel-notify` (`B-0003`) are incomplete; `alarms`/`home_widgets`/`app_shortcuts` Android-only | Full Tier-1 iOS parity: exclusive Impeller Metal, iOS 27 support, 1-frame lower touch latency in 3.50, `UITextInput` + floating cursor + Scribble + `UIEditMenuInteraction`, `Cupertino` library, full plugin ecosystem | **Flutter** (decisive lead if iOS + Android mobile parity matters) |

---

## 3. Widgets, Design Systems & UI Capabilities

### Design System Strategy

- **Hobel**: Brand-free semantic token core (`Kit` in `hobel-kit`) + desktop-focused `hobel-fluent` (Fluent 2) + `themes/opencode` (`@opencode/ui`). Intentionally avoids cloning Material or Cupertino (`PLAN.md`: "unified look, native behaviour"). Auto-scales hit targets via `Kit::for_cx` / `Metrics::touch` (>=44 pt).
- **Flutter 3.50**: Formally decoupled `package:material_ui` (Material 3, actively adding **Material 3 Expressive** variants) and `package:cupertino_ui` (iOS HIG) from the core SDK into standalone `pub.dev` packages (`dart fix` migration), alongside a style-neutral core `widgets` layer and thousands of community UI kits.

### Side-by-Side Mobile Widget & UI Pattern Matrix

| Category | Hobel (`hobel` + `hobel-kit` + `hobel-fluent`) | Flutter 3.50 (`widgets` + `material_ui` + `cupertino_ui` + `flutter/packages`) | Winner |
| --- | --- | --- | --- |
| **Layout primitives** | Taffy Flexbox, CSS Grid, Block, absolute/pin, `anchored_fit`, `sticky`, `Direction` RTL; `El::virtual_rows` / `virtual_list` (single homogeneous list) | Single-pass box constraints (`Row`, `Column`, `Wrap`, `Stack`, `LayoutBuilder`, `Table`), plus **Slivers** (`CustomScrollView`, `SliverAppBar`, `SliverList`, `SliverGrid`, `SliverPersistentHeader`, `SliverClipRRect`, `TreeSliver`, `two_dimensional_scrollables`) | **Flutter** (Slivers & 2D scrollables; Hobel's CSS Grid is nicer than Flutter's `GridView`, but mixed virtual viewports are still planned in `PLAN-0011`) |
| **App scaffold & navigation** | `Scaffold`, `TopAppBar`, `NavigationBar`, `WearScaffold`, `Navigator` / `NavStack` / `TabNav` (stack + edge-swipe + predictive back + `El::matched`), `headless::Drawer`, `TabStrip`, `BreadcrumbBar` | `Scaffold`, `AppBar`, `SliverAppBar` (collapsing/floating/snap), `BottomAppBar`, `NavigationBar`, `NavigationRail`, `NavigationDrawer`, `TabBar` + `TabBarView` (finger-tracked swipeable tabs), `Navigator 2.0` / `go_router` (typed deep links + nested shells + state restoration) | **Flutter** (collapsing `SliverAppBar`, swipeable `TabBarView`, `NavigationRail`, `go_router`) |
| **Pager / Carousel** | `CarouselState` / `hobel-fluent::Carousel` (button/key/timer driven; **no finger-tracked horizontal `PageView` / snap pager**) | `PageView` / `PageController` (physics-driven swipe paging), `CarouselView` (M3 weighted/uncontained carousels) | **Flutter** |
| **Sheets, dialogs & overlays** | `BottomSheet` with `SheetDetent` drag/snap, `Dialog` (`bottom_aligned`), `Popover`, `Menu` / `context_menu`, `Select`, `Combobox`, `Tooltip`, `ToastStack` / `ToastQueue`; **no dedicated `ActionSheet`**, **no leader/follower composited anchor** (`PLAN-0011`) | `ModalBottomSheet` / `DraggableScrollableSheet` / `CupertinoSheetRoute` / `CupertinoActionSheet`, `AlertDialog` / `SimpleDialog` / `AdaptiveDialog`, `SearchAnchor` / `SearchBar`, `MenuAnchor` / `DropdownMenu`, `SnackBar`, `MaterialBanner`, `OverlayPortal` + `CompositedTransformTarget`/`Follower` | **Flutter** |
| **Buttons & selection controls** | `Button`, `IconButton`, `FloatingActionButton`, `ProgressButton`, `SegmentedControl`, `Chip`, `Checkbox` (tri-state), `RadioGroup`, `Switch`, `Slider`, `Rating` | M3 `FilledButton` / `ElevatedButton` / `OutlinedButton` / `TextButton` / `IconButton` / `FloatingActionButton` (+ `.extended`, M3E FAB menu in progress) / `SegmentedButton`, `FilterChip` / `InputChip` / `ActionChip` / `ChoiceChip`, `Checkbox.adaptive`, `Radio`, `Switch.adaptive`, `Slider.adaptive`, `RangeSlider` | **Flutter** (adaptive controls, `RangeSlider`, richer chip variants, M3E) |
| **Form inputs & pickers** | `TextInput`, `TextArea`, `PasswordBox` reveal, `NumberField` (stepper + scrub), `DateField` / `DatePicker` / `MonthGrid`, `TimeField` / `TimePicker`, `DateTimeField`, `ColorPicker`, `SearchBar`, `Combobox`, `FieldBinding` | `TextField` / `TextFormField` + `Form` validation, `showDatePicker` / `showDateRangePicker`, `showTimePicker`, `CupertinoDatePicker` / `CupertinoPicker` (wheel pickers), `Autocomplete`, `DropdownButtonFormField` | **Tie** (Hobel includes `ColorPicker` and `NumberField`; Flutter has `Form` validation, `DateRangePicker`, and wheel pickers) |
| **Mobile list UX** | `ListTile`, `PullToRefresh`, `SwipeActionRow`, `SortableList` (drag + keyboard reorder), `Avatar`, `Badge`, `Card`, `Divider`, `EmptyState`, `Skeleton`, `Progress`, `ProgressCircle`, `Spinner` | `ListTile`, `RefreshIndicator.adaptive`, `Dismissible`, `ReorderableListView`, `ExpansionTile`, `CircleAvatar`, `Badge`, `Card`, `Divider`, `LinearProgressIndicator` / `CircularProgressIndicator.adaptive` | **Near parity** (Hobel has `Skeleton`, `SwipeActionRow` multi-actions, `EmptyState` built in; Flutter has `ExpansionTile` and adaptive indicators) |
| **Rich content & pro/AI widgets** | **First-party**: streaming `Markdown` (GFM, tables, tasks), `hobel-highlights` (80 languages), KaTeX `Math`, 17 native `hobel-mermaid` diagrams, `CodeEditor`, virtualized `DiffView`, `Tree`/`FileTree`, `Table`/`DataGrid`, `BarChart`/`LineChart`, `ImageZoom`, `ZoomPan` | Core ships none of these; available via `pub.dev` (`flutter_markdown_plus`, `fl_chart`, `flutter_math_fork`, `GenUI SDK` / `Flutter AI Toolkit`) with varying quality/maintenance | **Hobel** (major differentiator for developer tools, AI chat clients, and knowledge apps) |
| **Motion & visual effects** | Analytic `Spring(duration, bounce)`, `Blend::Merge`/`Additive`, `Scene` automatic layout animation + presence + `El::matched` hero transitions, `Choreography`, `GrowTrack` streaming climb, `Live<T>`, `hobel-fx` (glow, pulse, aurora, liquid metal, mesh gradients), `hobel-light` (2D SDF GI/glass), `backdrop_blur` | Implicit (`AnimatedContainer`, etc.) & explicit (`AnimationController` + `SpringDescription.withDurationAndBounce`), `Hero` transitions, `BackdropFilter` + `BackdropGroup`, `ShaderMask`, custom GLSL fragment shaders, `Rive`/`Lottie` packages | **Hobel** for built-in spring/layout-transition ergonomics & shader effects; **Flutter** for `BackdropGroup` and Rive/Lottie ecosystem |
| **Theming & dynamic color** | OKLCH color math, `Kit` semantic tokens, `Kit::from_palette`, `hobel-fluent` (Fluent 2), CSS forced-colors, `Cx::accent()` | Full Material 3 `ThemeData` / `ColorScheme.fromSeed` / `ThemeExtension`, Material You dynamic wallpaper schemes (`dynamic_color`), `CupertinoThemeData` | **Flutter** (for standard Android/iOS look; Hobel for custom branded UI) |

---

## 4. Native Android Platform & Device Capabilities

| Capability | Hobel (built-in) | Flutter 3.50 (core + `flutter/packages` + `pub.dev`) | Assessment |
| --- | --- | --- | --- |
| **Native Platform Views (Maps, WebView, Ads, custom Android Views)** | **Not supported** (planned in `PLAN-0008` Slice 3) | **Supported (3 modes)**: Texture Layer, Hybrid Composition, and **Hybrid Composition++ (HCPP)** on API 34+ Vulkan (SurfaceFlinger atomic compositing, unbuffered touch in 3.50); first-party `webview_flutter`, `google_maps_flutter`, `google_mobile_ads` | **Flutter** (decisive gap if app needs WebView, Maps, Ads, or third-party Android UI SDKs) |
| **Video playback & hardware decode** | `hobel-media` NDK `AMediaExtractor` + `AMediaCodec` -> `AImageReader` -> **CPU copy** (`ByteFrame` -> `NativeSurface`), no custom HTTP headers | `video_player` (ExoPlayer / Media3 1.9.x) using **zero-copy `SurfaceTexture`/external texture**, HLS/DASH adaptive streaming, audio track selection, DRM, custom HTTP headers | **Flutter** (zero-copy + ExoPlayer/Media3 feature set) |
| **Camera** | Both `Tx::capture_photo` (system camera intent) and `CameraStream` (Camera2 NDK `ACameraManager` -> `AImageReader`) | First-party `image_picker` (system camera) + `camera` (`camera_android_camerax` with video stabilization, zoom, flash, exposure, ML/barcode streaming via `mobile_scanner` / MediaPipe) | **Flutter** (CameraX features & QR/ML pipeline) |
| **Audio playback, recording & MediaSession** | Built-in AAudio output/routing, AAudio `.m4a`/`.wav` `Recorder`, and `MediaControls` (`MediaSession` + foreground `mediaPlayback` service) | Via mature packages (`just_audio`, `audio_service`, `record`, `flutter_sound`) | **Hobel** (zero-dependency built-in stack, no plugin sprawl) |
| **Notifications & Push (FCM)** | Built-in local notifications (`hobel-notify`: channels, actions, API 33+ permission, cold-start clicks). **No FCM / remote push** | `flutter_local_notifications` + official `firebase_messaging` (FCM), `onesignal`, etc. | **Flutter** (remote push / FCM) |
| **Alarms, App Shortcuts & Home Screen Widgets** | **Built-in**: Direct Boot `AlarmManager.setAlarmClock` + foreground ringing service + lock-screen Activity, `ShortcutManager` static/dynamic/pinned shortcuts, `RemoteViews` home screen widgets (`hobel::home_widgets`) | `quick_actions` (first-party shortcuts); `home_widget`, `android_alarm_manager_plus`, `alarm` (community packages, often needing custom Kotlin/Glance boilerplate) | **Hobel** (unusually strong built-in Android system integration) |
| **Background execution** | Built-in `hobel::background` (`JobScheduler` / `JobService` cold-starting Rust without an Activity) | `workmanager` / `flutter_background_service` (WorkManager + headless Dart isolate) | **Tie** (Hobel built-in `JobScheduler` vs Flutter `workmanager` maturity) |
| **File / Photo / Folder Pickers (SAF)** | Built-in `pick_file`, `pick_files`, `pick_photos` (Android 13+ Photo Picker), `pick_save_file`, `pick_folder` (SAF tree grants + direct POSIX FD streaming, zero cache copy) | First-party `file_selector` + `image_picker` + `file_picker` (community; often copies to cache unless configured) | **Hobel** (clean zero-copy FD streaming + built-in SAF folder picker) |
| **Clipboard, Share, Deep Links & OAuth** | Built-in: text/HTML/sensitive/image clipboard (`HobelClipboardProvider`), outgoing + incoming share target, App Links/custom schemes, Custom Tabs `open_auth_session` | Core `Clipboard` (text only; `super_clipboard` for images/HTML), `share_plus`, `receive_sharing_intent`, `app_links` / `go_router`, `flutter_web_auth_2` | **Hobel** (unified first-party coverage with image/sensitive clipboard and incoming share target built in) |
| **Biometrics, Keystore, Connectivity, Location** | Built-in: `BiometricPrompt`, Android Keystore AES-256-GCM (`Credentials::system`), `ConnectivityManager`, `LocationManager` (no Play Services) | `local_auth` (first-party), `flutter_secure_storage`, `connectivity_plus`, `geolocator` (Fused Location Provider + geofencing + background tracking) | **Tie** (Hobel has zero-Play-Services built-ins; Flutter has richer location/geofencing plugins) |
| **Specialized hardware & services (BLE, NFC, Sensors, Contacts, Calendar, Telephony, Health, Payments, Maps, On-device AI)** | **Not built in** (explicitly deferred in `B-0004`); extensible via app-local Kotlin (`android/src` + manual JNI) | Rich `pub.dev` ecosystem + official Google integrations: `google_maps_flutter`, `in_app_purchase`, `pay`, `flutter_blue_plus`, `nfc_manager`, `sensors_plus`, `health`, `flutter_contacts`, **MediaPipe** (20 on-device LiteRT tasks in 3.50), **Firebase** suite | **Flutter** (overwhelming ecosystem lead) |
| **Native interop ergonomics** | App-local Kotlin files compiled automatically in `hobel build` (`<crate>/android/src`), manual JNI glue | **Stable `JNIgen` + `FFIgen` + Pigeon native interop** (Flutter 3.50) allowing direct synchronous calls to Java/Kotlin/Android/Jetpack APIs from Dart without platform-channel serialization | **Flutter** (auto-generated typed bindings via `JNIgen`) |

---

## 5. Developer Experience, Tooling & Testing on Mobile

| Area | Hobel | Flutter 3.50 | Advantage |
| --- | --- | --- | --- |
| **Mobile hot reload** | **Not supported on Android/iOS** (`hobel run -d android` does full rebuild + APK install + relaunch; desktop has `subsecond::HotFn` ~1-8 s; sub-100 ms literal reload + `adb reverse` planned in `PLAN-0009`) | **Sub-second stateful JIT hot reload** (~200-800 ms) on Android emulators and physical Android/iOS devices over USB/Wi-Fi | **Flutter** (massive iteration-speed advantage on mobile) |
| **Live inspector & profiler on device** | `hobel inspect` exists on desktop only; **not wired on Android/iOS** | Full **Flutter DevTools** on live Android/iOS devices: Widget Inspector, Layout Explorer, Frame/Raster timeline, CPU profiler, Memory/GC heap diff, Network inspector, App Size analyzer, Deep Link validator | **Flutter** |
| **Desktop mobile preview** | `hobel run --mobile[=phone|tablet|watch]` with safe areas, touch controls, and `F8` virtual keyboard | Widget Previewer + `device_preview` community package + desktop/Chrome runners | **Hobel** (built-in CLI flag with watch/phone/tablet + virtual keyboard) |
| **Headless & automated testing** | Built-in deterministic virtual-clock CLI (`--snap`, `--tree`, `--script`, `--trace`, `--strip`, `--video`), `TestApp::{phone, tablet, watch}`, `hobel-ref` CPU oracle, host-runnable Android state-machine unit tests | `flutter_test` (`WidgetTester`, `FakeAsync`, `matchesGoldenFile`, `meetsGuideline` a11y matchers), `integration_test` on real Android devices, `espresso` package, official Dart/Flutter **MCP server** & AI coding plugins (3.50) | **Tie** (Hobel has superior deterministic CLI/video/reference-oracle verification; Flutter has richer on-device integration testing & IDE/MCP live-reload loop) |
| **Stability & maturity** | Pre-release (`0.0.0-dev`), pinned git revs, 9 `[patch.crates-io]` overrides, APIs actively evolving | Mature 3.50 stable release, semantic versioning, 1M+ Play Store apps, formal RFC process, breaking-change migration guides + `dart fix` | **Flutter** |

---

## 6. Key Gaps in Hobel vs Flutter on Android (Ranked by Mobile Impact)

1. **No mobile hot reload or live on-device inspector (P0 — DX bottleneck)**: Every UI tweak on a real Android phone requires rebuilding/reinstalling the APK (`PLAN-0009` closes literal/token reload + `adb reverse`; wiring `inspector` over `adb reverse` closes live inspection).
2. **No `PlatformView` embedding (P0 for apps needing WebView / Maps / Ads)**: Cannot embed native Android `View`, `WebView`, or Google Maps inside a Hobel layout (`PLAN-0008` Slice 3).
3. **No process-death state restoration (P0 for production Android UX)**: Backgrounded apps killed by Android's LMK lose route, scroll position, and unsaved form drafts (`PLAN-0008` Slice 2).
4. **Missing Android Autofill & system Spellcheck (P1 for forms & text apps)**: Password managers, OTP autofill, and red-squiggle system spellcheck do not work on Android today.
5. **No Android-native overscroll physics / `PageView` / Material 3 theme option (P1 for Android feel)**: Android scroll views use iOS rubber-band physics instead of Material stretch/clamp; there is no finger-tracked horizontal `Pager`/`TabView`, no foldable `FoldingFeature` API, and no Material 3 / Material You tonal-palette theme crate.
6. **CPU-copied Android video frames & no wide-gamut Android surface (P1 for media apps)**: `hobel-media` copies decoded `AImageReader` YUV planes on CPU rather than importing zero-copy `AHardwareBuffer`/`SurfaceTexture` into `wgpu`, and `wide_color` is macOS-only.
7. **No remote push (FCM) or specialized device crates (P2 — app-dependent)**: FCM, BLE, NFC, sensors, payments, and Maps require app-local Kotlin + manual JNI (unlike Flutter's `pub.dev` + `JNIgen`).
8. **iOS mobile parity gaps (P1 if targeting both mobile OSes)**: `hobel-media` and `hobel-notify` are stubbed on iOS (`B-0003`), iOS `UITextInput` handles/loupe/floating cursor are incomplete (`PLAN-0008` Slice 1), and `arm32` (`armeabi-v7a`) is unsupported on Android.

---

## Recommendation

- **Choose Flutter 3.50** for **general-purpose consumer Android/iOS apps** where fast mobile iteration (JIT hot reload), Material 3 / Cupertino fidelity, embedded Maps/WebView/Ads (`HCPP`), push notifications (FCM), autofill, process restoration, foldable support, or a deep plugin ecosystem (payments, Firebase, BLE, MediaPipe) decide delivery speed.
- **Choose Hobel** for **Rust-first, custom-branded, high-craft multi-platform apps (Desktop + Android + Web)**—especially developer tools, AI/agent clients, editors, dashboards, or Android system utilities (alarm clocks, Wear OS companions, offline-first media/SAF tools)—where Hobel's single Rust codebase, analytic SDF rendering, zero-rebuild springs, built-in streaming Markdown/Mermaid/Diff/CodeEditor widgets, Gradle-free packaging, and deterministic headless verification outweigh Flutter's mobile ecosystem lead.
- **If investing in Hobel for Android competitiveness**, prioritize in order:
  1. Execute **`PLAN-0009` Slices 1–2** (sub-100 ms token/literal reload + `adb reverse` dev tunnel) and expose `hobel inspect` over the same tunnel.
  2. Execute **`PLAN-0008` Slices 2–3** (`onSaveInstanceState` process restoration + separate `ExternalSurface` zero-copy `AHardwareBuffer` video/camera vs `PlatformView` Android `View`/WebView embedding).
  3. Close **Android form & feel parity**: wire Android `AutofillManager` to existing `El::autofill`, wire `TextServicesManager` in `hobel-spell`, add an Android stretch/clamp overscroll mode + finger-tracked `Pager` widget in `hobel-kit`, and expose `WindowLayoutInfo` foldable posture.

---

## Sources accessed (2026-12-13)

- **Hobel repository (source audit)**: `ARCHITECTURE.md`, `PLAN.md`, `ANDROID.md`, `IOS.md`, `crates/hobel/src/platform/android/**`, `crates/hobel/android/**`, `crates/hobel/src/runtime/**`, `crates/hobel/src/a11y/android/**`, `crates/hobel-kit/src/**`, `crates/hobel-fluent/src/**`, `crates/hobel-motion/src/**`, `crates/hobel-media/src/**`, `crates/hobel-spell/src/android.rs`, `crates/hobel-notify/src/android.rs`, `crates/hobel-cli/src/**`, `scripts/android_app.py`, `.project/research/RES-ui-framework-landscape-2026.md`, `.project/plans/0008-ios-text-platform-views-restoration/plan.md`, `.project/plans/0009-literal-hot-reload-and-mobile-dev/plan.md`, `.project/backlog/B-0003-ios-media-and-notify.md`, `.project/backlog/B-0004-specialized-device-apis.md`.
- **Flutter 3.50 release announcement (Nov 11, 2026)**: https://docs.flutter.dev/blog/whats-new-in-flutter-3-50
- **Flutter Android Platform Views & HCPP**: https://docs.flutter.dev/platform-integration/android/platform-views
- **Flutter Material & Cupertino decoupling**: https://docs.flutter.dev/release/breaking-changes/material-ui-and-cupertino-ui
- **Flutter Material widget catalog**: https://docs.flutter.dev/ui/widgets/material
- **Flutter Android Predictive Back**: https://docs.flutter.dev/platform-integration/android/predictive-back
- **Flutter Automatic Platform Adaptations**: https://docs.flutter.dev/ui/adaptive-responsive/platform-adaptations
- **Flutter Android State Restoration**: https://docs.flutter.dev/platform-integration/android/restore-state-android
- **Flutter Large Screens & Foldables**: https://docs.flutter.dev/ui/adaptive-responsive/large-screens
- **Flutter first-party packages**: https://github.com/flutter/packages/
- **Flutter Material 3 Expressive tracking**: https://github.com/flutter/flutter/issues/168813
