---
name: "hobel-mobile"
description: "Build and ship polished Android, iOS, and Wear OS mobile apps with Hobel: on-device debug reload, gesture arbitration, stylus input, mobile Scaffold, NavigationBar, TopAppBar, BottomSheet detents, PullToRefresh, SwipeActionRow, WearScaffold, Navigator with predictive back and edge swipe, safe-area vs animated keyboard insets, haptics, IME, Android OS capabilities (SAF pickers, camera, AAudio/MediaControls, Keystore, biometrics, location, share, Custom Tabs OAuth, Direct Boot alarms, home widgets, app shortcuts, JobScheduler), and APK/AAB/AAR or iOS IPA/XCFramework packaging. Use on top of the hobel skill whenever building mobile UI, touching android_main!, AndroidManifest.xml, mobile capabilities in Hobel.toml, Wear OS screens, or Android/iOS builds."
license: "MIT"
compatibility: "OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, GitHub Copilot"
metadata:
  version: "1.1.0"
  created: "2026-12-13T20:48:00+01:00"
  updated: "2026-12-15T17:05:00+01:00"
  verified: "2026-12-15"
  owner: "hobel"
  delete-when: "Hobel mobile hosts or APIs materially change without refreshing this skill."
  keywords: "hobel,dev-reload,gesture-arbitration,stylus,adb-reverse,mobile,android,ios,wear-os,scaffold,bottom-sheet,predictive-back,insets,ime,apk,aab,aar,ipa,xcframework"
---

# Hobel Mobile (Android, iOS, Wear OS)

General Hobel architecture, layout, theming, and headless verification live in the `hobel` skill. Load this skill alongside `hobel` (and `android-testing` for device/emulator QA) whenever building mobile UI, mobile OS integrations, or Android/iOS release packages.

## Workflow

1. **Scaffold mobile targets cleanly:** `hobel create my-app --platforms desktop,android,ios` (or add `crate-type = ["cdylib", "rlib"]` + `hobel::android_main!(start)` and declare `[app]` / `[app.capabilities]` / `[build.android]` / `[build.ios]` in `Hobel.toml`).
2. **Use touch-adaptive tokens and mobile shells:** build components with `Kit::for_cx(cx.system_dark(), cx)` (or `Kit::dynamic_for_cx(cx.system_dark(), cx)` to adopt Android 12+ Material You `Cx::dynamic_palette()` with WCAG contrast and `forced-colors` precedence) so touch devices automatically get >=44 pt hit targets; a control that must stay drawn small gets its 44 pt from `El::hit_outset(pts)` / `El::hit_outset_sides(l, t, r, b)` (an invisible hit area: no layout or pixel change, stops at a clipping or scrolling ancestor, reported in the accessibility bounds). Check `Cx::has_hardware_keyboard()` to switch tablet/2-in-1 shells between touch-first and keyboard-driven layouts live on attach/detach. Compose screens with `Scaffold`, `TopAppBar`, `NavigationBar` (`Floating` or `Docked`), `FloatingActionButton`, `ListTile`, `Chip`, `Avatar`, `ProgressButton`, `EmptyState`, `BottomSheet`, `PullToRefresh`, `SwipeActionRow`, `Pager` / `SwipeableTabView`, and `Navigator` / `NavStack` / `TabNav` — or `WearScaffold` when `cx.is_round_screen()` is true.
3. **Handle insets, foldables, overscroll, keyboard, and back navigation properly:**
   - Keep `Cx::safe_area()` (`[top, right, bottom, left]` in dp) separate from `Cx::keyboard_inset()`.
   - Never add them together; compute `let bottom = bottom.max(cx.keyboard_inset());` when opting into manual keyboard placement (otherwise Hobel automatically pads fixed-height content above the soft keyboard).
   - Read `Cx::display_features()` and `Cx::fold_posture()` (`Flat` / `HalfOpened`) to keep panes and dialogs off foldable hinges; test with `TestApp::foldable_book()` and `TestApp::foldable_tabletop()`.
   - Touch scroll defaults to `Overscroll::Auto` (Material edge stretch on Android, rubber-band on Apple; respects `Cx::is_reduced_motion()` by clamping). Override per viewport with `El::scroll_overscroll(Overscroll::Stretch | Clamp | RubberBand)`.
   - Mount dismissible panels with `El::on_escape` or `BottomSheet::mount` / `Navigator` so Android 14+ predictive back (`OnBackAnimationCallback`) claims back only when a target exists and hands root back to the OS cleanly.
   - Android Back arrives as `Key::Escape`. An app that needs Escape for itself (a terminal, a remote desktop) returns `false` when `tx.key_from_back()` and handles only the keyboard's key. Test Back with `TestApp::press_back`, which returns whether anything took it.
   - A modal opened by touch leaves the soft keyboard closed: its text field gets the focus only with `El::autofocus` or `El::modal_focus_field(true)`.
4. **Respect mobile lifecycle & GPU constraints:**
   - Return immediately from the `hobel::android_main!` entry function after `App::run()`; never block or call `std::process::exit`.
   - Wire `App::on_visibility`, `App::on_focus`, `App::on_rest`, `App::on_memory_warning`, `App::on_open_url`, and `App::on_receive_share`.
   - Keep `TopAppBar::frosted(false)` (the default) unless justified, because live `backdrop_blur` splits mobile TBDR render passes and enables `COPY_SRC` (disabling UBWC/AFBC compression).
   - Keep flex and Markdown nesting shallow (Android and iOS run without Taffy stack continuation).
5. **Verify across phone, tablet, watch, and real emulator/device:**
   - Fast loop: `hobel test --headless` (`TestApp::phone`, `TestApp::tablet`, `TestApp::watch`, `TestApp::foldable_book`, `TestApp::foldable_tabletop` + `a11y_issues()`), `hobel run --mobile phone` (`F8` toggles 300 pt soft keyboard), and `--snap` with `--mobile phone --safe-area ... --keyboard 300`.
   - Real Android check: `hobel doctor --android`, `hobel run -d android`, `hobel logs`, and TalkBack / rotation / keyboard verification.
   - Live app evidence: after attaching to the debug app, run `hobel inspect -d "$serial" --tap key:editor --type 'Sample' --settle --screenshot after.png`. Use `--burst motion.png` with a tap or swipe for motion, or `--script flow.json` for multiple steps on one connection. On iOS Simulator, use `-d ios-simulator`.

### Device development and input

- In `Hobel.toml`, configure `[run]` keys `tokens`, `reload_assets` or `literals`. Register `AppHandle::watch_dev_reload` from `App::on_ready`. Run `hobel run -d android`, `hobel run -d <serial>` or, on a Mac, `hobel run -d simulator`. Keep the CLI attached. See [mobile packaging](references/ios-and-packaging.md) for authentication, source validation, build fingerprints and Swift bridges.
- For Android device setup, Kotlin bridges, Gradle dependencies and stylus samples, see [Android capabilities](references/android-capabilities.md). Rebuild the Kotlin host and native library together after updating Hobel.
- Start with ordinary axis routing. Use `.touch_gesture_priority(1)` to resolve same-axis competition, `.touch_gesture_team(7)` on cooperating two-finger handlers and `.coordinated_scroll()` on a bounded inner vertical list for handoff. Handle cancellation. Test the same drag in each direction and check which recognizer wins with `hobel inspect --device android:<serial> --gestures --swipe 144,410,145,220`.
- The `examples/mobile-lab` journal exercises a horizontal picker inside a long vertical feed. Expand a record and change its theme, region or title. Check that the selected site and expanded record survive.

### Read on demand

| Task | Read |
| --- | --- |
| Android OS APIs (SAF pickers, camera, audio/video/`MediaControls`, notifications, Keystore, biometrics, location, share, Custom Tabs OAuth, alarms, home widgets, app shortcuts, `JobScheduler`) | [references/android-capabilities.md](./references/android-capabilities.md) |
| Packaging (`hobel build apk/aab`, Gradle AAR, iOS `.app`/`.ipa`/XCFramework, `configChanges`, signing, and current platform limits) | [references/ios-and-packaging.md](./references/ios-and-packaging.md) |

## Minimal mobile shell pattern

```rust,hobel-skill-check
use hobel::{Cx, El, col, text};
use hobel_kit::{
    BottomSheet, BottomSheetState, Kit, ListTile, NavDestination, NavigationBar, Scaffold,
    SheetDetent, TopAppBar, glyphs,
};

#[derive(Default)]
pub struct MobileState {
    settings: bool,
    sheet: BottomSheetState,
}

pub fn mobile_view(s: &MobileState, cx: &mut Cx<MobileState>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    BottomSheet::new("details", &s.sheet)
        .title("Item details")
        .bind(|s: &mut MobileState| &mut s.sheet)
        .max_width(640.0)
        .child(col().w_full().padding(16.0).child(text("Sheet body").color(k.c.text_base)))
        .mount(&k, cx);

    let body = col().w_full().child(
        ListTile::new("Field Notes")
            .subtitle("Tap to open sheet")
            .on_press(|s: &mut MobileState| s.sheet.open(SheetDetent::Half))
            .build(&k),
    );

    Scaffold::new(body)
        .top_app_bar(TopAppBar::new("Notes"))
        .navigation(
            NavigationBar::new("Sections", if s.settings { "settings" } else { "home" })
                .destination(NavDestination::new("home", "Home", &glyphs::SEARCH))
                .destination(NavDestination::new("settings", "Settings", &glyphs::COPY))
                .on_select(|s: &mut MobileState, key| s.settings = key == "settings"),
        )
        .build(&k, cx)
}
```

## Honest current platform limits (do not promise these without checking backlog/plans)

- **No embedded native `PlatformView` yet** (cannot embed Android `WebView` or Google Maps inside a Hobel layout; tracked in `PLAN-0008`).
- **No `onSaveInstanceState` process-death restoration yet** (persist critical drafts off-thread via `AppDirs`/`Prefs`; restoration tracked in `PLAN-0008`).
- **Android ABI & minSdk:** `arm64-v8a` and `x86_64` only (`armeabi-v7a` unsupported), `minSdk = 26`.
- **Android IME & forms:** `El::autofill` exposes explicitly hinted `.on_edit(...)` fields to the enabled Android autofill service; use `.role("form")` to separate forms and `El::on_submit` or a default button to signal submission. `Autofill::Off` excludes a field. Native selection handles, magnifier, floating Cut/Copy/Paste + spelling replacement/Learn toolbar, system `SpellCheckerSession` (with Hunspell fallback via `hobel_spell::registered`), `InputMode`, `ImePurpose::Terminal` on an `El::ime_cursor` caret (keyboard without suggestions, autocorrect or learning), BiDi, and opt-in `El::on_ime_content` rich attachment insertion (`InputConnection.commitContent` with `TestApp::commit_ime_content`) work.
- **Remote push & specialized hardware:** `hobel_notify::push` provides a Play-Services-free Android push seam (`register_unified_push` / `unregister_unified_push` + `HobelUnifiedPush.kt`, plus optional `HobelFirebaseMessagingService.kt` template). BLE/NFC/sensors/payments (`B-0004`) are not built in; add app-local Kotlin under `<crate>/android/src/` (`build.android.kotlin_src`) when required.
- **Live edits** work on debug Android and iOS Simulator launches. Structural changes require relaunch. Physical iPhone reload requires a separate paired USB bridge. Release builds skip the reload channel.
- **iOS gaps:** `hobel-media` and `hobel-notify` compile to unsupported/no-op stubs on iOS (`B-0003`); `app_shortcuts`, `home_widgets`, and `alarms` are Android-only.
