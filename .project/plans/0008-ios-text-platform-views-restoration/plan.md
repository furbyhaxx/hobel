---
document:
  type: "plan"
  id: "PLAN-0008"
  title: "iOS text-input polish, native platform-view contract, and mobile process restoration"
  description: "Finish iOS UITextInput selection handles, loupe, floating cursor, and autofill; define a clean native platform-view vs texture-producer contract; add off-frame-loop ephemeral process state restoration."
  status: "draft"
  revision: 1
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-10T14:52:18+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Initial plan derived from RES-ui-framework-landscape-2026 (Flutter mobile polish)"
      changes: ["Created PLAN-0008 covering iOS UITextInput selection polish, platform views, and state restoration"]
---

# iOS text-input polish, native platform-view contract, and mobile process restoration

## Outcome

Hobel apps on iOS and Android feel indistinguishable from first-party native apps during text editing, app-switching, and native-view embedding:
- iOS text fields support native-grade selection handles, magnifying loupe, spacebar floating cursor, edit menu, autofill/password hints, Scribble, and bidi scroll-while-dragging.
- Apps can embed native OS views (maps, webviews, platform controls) or zero-copy external textures (camera, video, GPU) through two distinct, honest contracts with documented platform behavior.
- Mobile apps survive OS background process kills by restoring route, scroll anchor, focus, and draft selection via bounded, off-frame-loop ephemeral state restoration.

## Progress

- **Done** — iOS `UITextInput` bridge (`crates/hobel/src/platform/ios/text/{doc,input,session,traits}.rs`), Android `InputConnection` & selection (`crates/hobel/src/platform/android/selection*.rs`), macOS restorable state (`crates/hobel/src/platform/macos/restorable_state.rs`), zero-copy media surfaces (`crates/hobel-media`).
- **Now** — Slice 1: iOS `UITextInput` geometry, selection handles, loupe, floating cursor, and autofill.
- **Next** — Slice 2: cross-platform ephemeral `RestorationStore` for iOS/Android/macOS/web.
- **Later** — Slice 3: distinct `ExternalSurface` vs `PlatformView` embedding contract for iOS/Android/desktop.

## Current behavior and entry points

| Area | Current files |
|---|---|
| iOS text bridge | `crates/hobel/src/platform/ios/text.rs`, `crates/hobel/src/platform/ios/text/{doc,input,session,traits}.rs`, `crates/hobel/src/platform/ios/edit_actions.rs` |
| iOS host & lifecycle | `crates/hobel/src/platform/ios/{host,lifecycle,view,keyboard}.rs` |
| Android selection & lifecycle | `crates/hobel/src/platform/android/{selection,selection_jni,stack,system_api}.rs`, `crates/hobel/android/` |
| macOS state restoration | `crates/hobel/src/platform/macos/restorable_state.rs` |
| Native media surfaces | `crates/hobel-media/src/`, `crates/hobel/src/render/native_surface_tests.rs` |

## Slice 1 — iOS `UITextInput` selection, loupe, floating cursor, and autofill

**Goal:** close every remaining feel gap between `HobelTextInput` and native iOS `UITextView`/`UITextField`.

- [ ] Audit and complete UTF-16 geometry callbacks in `crates/hobel/src/platform/ios/text/input.rs`: `firstRectForRange:`, `caretRectForPosition:`, `selectionRectsForRange:`, `closestPositionToPoint:`, and `characterRangeAtPoint:` — including wrapped lines, RTL/bidi runs, and scrolled containers.
- [ ] Implement `beginFloatingCursorAtPoint:`, `updateFloatingCursorAtPoint:`, and `endFloatingCursor` so spacebar trackpad scrubbing moves the caret smoothly with Hobel's live caret rendering and haptic ticks.
- [ ] Add touch selection handles and magnifying loupe overlay in `hobel-kit` mobile controls (`crates/hobel-kit/src/mobile/`), driven by `GestureArena` (`PLAN-0007`) with edge auto-scrolling while dragging a handle.
- [ ] Map `ImePurpose` to `UITextContentType` (username, password, one-time-code, email, URL, credit-card) and verify `UIEditMenuInteraction` positioning avoids notches, dynamic island, and keyboard inset.
- [ ] Add automated unit tests in `crates/hobel/src/platform/ios/text/tests.rs` for UTF-16 surrogate pairs, bidi selection rects, floating cursor state transitions, and deferred trait reloads.

**Done when:** iOS simulator/device checklist passes for Latin, CJK IME composition, Arabic/Hebrew bidi selection, spacebar floating cursor, handle drag with edge-scroll, and password autofill.

## Slice 2 — Cross-platform ephemeral process restoration

**Goal:** provide a uniform, key-addressed, bounded ephemeral restoration API that hosts persist across OS process kills without ever doing file I/O in the frame loop.

- [ ] Add `crates/hobel-core/src/restore.rs` (`RestorationBucket`, versioned compact binary/JSON encoder, hard size cap e.g. 64 KiB per window, zero `std::fs` so `wasm32` works via `sessionStorage`).
- [ ] Expose `Cx::restore_state` / `Tx::save_restorable(key, value)` for small UI state (route ID, scroll anchor, focused key, draft selection).
- [ ] Wire platform hooks:
  - Android: `onSaveInstanceState` / `Bundle` in `crates/hobel/android/` and `platform/android/lifecycle`.
  - iOS: `NSUserActivity` / `UIScene` state restoration in `platform/ios/lifecycle.rs`.
  - macOS: unify with existing `platform/macos/restorable_state.rs`.
  - Web: `window.sessionStorage` with per-tab scope.
- [ ] Flush restorable state only on background/suspend/checkpoint callbacks, never on frame ticks.

**Tests:**
- Unit tests in `hobel-core` verifying version mismatch discard, byte-budget enforcement, and round-trip serialization.
- Integration test simulating cold relaunch from serialized `RestorationBucket` restoring scroll offset and active route.

**Done when:** killing and relaunching an app (or simulating relaunch in headless tests) restores route, scroll anchor, and draft state with 0 UI-thread file I/O during active frames.

## Slice 3 — Native `PlatformView` vs `ExternalSurface` contract (sparse)

- Formally separate two capabilities in `crates/hobel`:
  1. `ExternalSurface` (GPU texture producer for camera, video, WebGL/Vulkan/Metal renderers — full transforms, clips, shaders, 120 Hz compositing).
  2. `PlatformView` (native OS view hole/hybrid composition for `WKWebView`/`Android WebView`/Maps — explicit per-OS limits on clipping, opacity, transforms, z-order, focus, IME, and a11y).
- Provide Android `SurfaceTexture`/`HardwareBuffer` + Hybrid Composition adapter, iOS `UIView` overlay sync in `CATransaction`, and desktop native child-view handle hook.

## What not to do

- Never conflate `ExternalSurface` (texture import) with `PlatformView` (native OS view hierarchy); document the exact tradeoffs for app authors.
- Never write restoration data to disk inside `frame_step` or on a periodic idle timer.
- Never use restoration as a substitute for durable app persistence.
