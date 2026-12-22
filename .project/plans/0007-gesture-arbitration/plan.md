---
document:
  type: "plan"
  id: "PLAN-0007"
  title: "Unified gesture arbitration (GestureArena) for nested pointer and touch interactions"
  description: "Introduce a deterministic per-pointer gesture arena state machine to resolve conflicts between nested scroll views, drags, carousels, text selection, taps, long-presses, and pinch/rotate."
  status: "draft"
  revision: 19
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-22T13:08:46+01:00"
  created_by: "nukii"
  updated_by: "agent"
  changelog:
    - revision: 19
      reason: "Record touch replay and inspector evidence"
      changes: ["Distinguish the Android emulator and deterministic tests from hardware coverage"]
---

# Unified gesture arbitration (GestureArena) for nested pointer and touch interactions

## Outcome

Nested interactive controls — horizontal carousels inside vertical lists, text selection inside pagers, swipe-to-dismiss rows inside scroll views, tap vs double-tap vs long-press vs drag, and two-finger pinch interrupting a single-finger drag — resolve cleanly without fighting or firing conflicting handlers. Every gesture resolution is deterministic on Hobel's virtual clock and traceable in `--trace` and the live inspector.

## Progress

- **Done** — Pointer-owned arenas arbitrate touch presses, axis slop, active selection, pinch preemption and competing mouse ancestor thresholds. Windows `WM_POINTER` and Android `MotionEvent` stylus/eraser contacts (`TouchTool`, `TouchSample`) use 4 pt pen slop.
- **Done** — `hobel inspect --gestures` captures arena candidates, slop, timers, winners and cancellations independently of frame submissions.
- **Done** — Android `HobelView` supplies scaled touch slop at initialization and configuration changes. The page stack caches logical points and new contacts snapshot the threshold. Check `host_touch_slop` and `touch_slop_uses` plus the Android stack touch test.
- **Done** — `El::touch_gesture_priority(i8)` ranks eligible same-axis touch claims and drags against the nearest viewport at slop. Equal priorities keep the direct drag or innermost claimant and viewport order. Run `touch_gesture_priority` in `arena_integration_tests.rs` to cover ties, axis filtering, cancellation and slop.
- **Done** — UIKit forwards Apple Pencil force and angles as `TouchTool::Stylus` on real contact events. Synthetic cancellation uses no sample. Verify `pencil_preserves` and `touch_forwarding_skips` plus a Pencil stroke on hardware.
- **Done** — Android reads `ViewConfiguration.getDoubleTapTimeout()` with touch slop. `touch_double_tap_interval` exercises the independent mouse and touch intervals.
- **Done** — `El::touch_gesture_team(u32)` scopes two-finger pan, pinch and rotation to matching members along the hit path. `touch_gesture_team` tests channel sharing, decline and cancellation.
- **Done** — `WM_POINTER` pens report `TouchTool::Stylus` and available pressure through the shared contact route. `windows_touch_core_distinguishes` checks that synthetic contacts do not inherit the sample.
- **Done** — Web canvas pointer and drag callbacks receive the current pen sample without changing winit mouse routing or adding per-move JSON. Check the bridge pen regression and `pen_sample` angle conversion.
- **Done** — Android Kotlin and Rust builds, WebAssembly checking and 102 web fixture tests passed. The combined Windows run passed the touch routes including team arbitration. The custom mobile journal combines horizontal site selection with vertical scrolling.
- **Done** — On the Android 16 emulator, a horizontal swipe over the site picker preserved the expanded record and feed position. A vertical swipe there scrolled the journal and pinned the section heading. The inspector showed the slop transition cancelling tap, double tap and hold before accepting vertical scroll. Both steady-state arena allocation tests passed for 1,000 iterations.
- **Now** — The five canonical conflicts have regression coverage. The emulator accepted an injected stylus swipe, which does not establish hardware pressure or tilt behavior.
- **Next** — Replay with a physical Android stylus and Apple Pencil, including foreground loss and pointer reuse.

## Implementation order and verification

The input runtime owns contact classification and arbitration. The viewport consumes the winning scroll stream and decides where unused distance goes. Keep scrolling policy out of the arena. Coordinate shared exports and the mobile-lab example on the integration branch.

1. Capture the existing arena, touch, pointer and phased gesture results with HOBEL_PAINT_KEEP_STRICT=1 and `cargo test -p hobel --lib -- arena touch pointer gesture`. In `crates/hobel/src/runtime/input/touch_machine.rs`, start with the existing 8 pt finger and 4 pt pen defaults. Trace both the pending query and the actual transition. Use one resolved logical threshold per contact for both, including after a scale change. Wire a real host setting where available, sanitize invalid inputs and keep unidentified tools on touch defaults. Exercise just below, equal and just above the threshold, cancellation and reused pointer IDs.
2. Audit each host for pen identity and OS timing settings. Record supported values and fallback behavior per host. Preserve the virtual clock and fence late timer delivery. Verify the same swipe on a touch device and in deterministic replay, with `hobel inspect --gestures` showing the same winner.
3. Test opt-in teams alongside default routing. Resolve ties by existing hit-path order. Verify competing axes, cancellation exactly once on preemption, lost focus or unmount, and no ghost tap after pinch. Exercise a Kit control before stabilizing builders.
4. In mobile-lab, swipe a carousel inside a vertical feed, then interrupt a drag with pinch. Compare allocation counts for repeated moves with tracing disabled, using paired perf builds. Record host, tool, trace and untested devices separately. Require no steady-state allocations and no change to default mouse behavior.

## Current behavior and entry points

| Area | Current files |
|---|---|
| Arena & routing | `crates/hobel/src/runtime/input/arena.rs`, `crates/hobel/src/runtime/input/arena_routing.rs` |
| Touch & hold state machine | `crates/hobel/src/runtime/input/touch.rs`, `crates/hobel/src/runtime/input/touch_machine.rs` |
| Pointer claims & drag axis lock | `crates/hobel/src/runtime/input/pointer/claim.rs`, `crates/hobel/src/runtime/input/pointer/drag.rs`, `crates/hobel/src/runtime/input/pointer/claims_drag_axis_tests.rs` |
| Phased gestures (pinch/rotate/touch wheel) | `crates/hobel/src/runtime/input/gesture.rs`, `crates/hobel/src/runtime/input/touch_pinch_tests.rs` |
| Selection & scroll | `crates/hobel/src/runtime/selection/`, `crates/hobel/src/runtime/scroll/touch.rs` |
| Platform touch input | `crates/hobel/src/platform/ios/touch.rs`, `crates/hobel/src/platform/android/touch.rs`, `crates/hobel/src/platform/win32/touch_input.rs` |

Touch presses register their hit-path candidates in pointer-owned arenas. Crossing slop picks a drag, scroll or active selection there; a second finger cancels the single-finger owner before entering pinch. The arena evaluates competing mouse ancestor thresholds with the shared claim machine. Known Windows and Android pen contacts use a 4-point slop; other contacts use the host finger threshold or 8 points by default. The touch, hold and phased-gesture machines still carry out the chosen gesture's effects.

## Slice 1 — Pure `GestureArena` state machine

**Goal:** build a zero-allocation-steady-state `hobel::machine` arena under `crates/hobel/src/runtime/input/arena.rs` that arbitrates competing recognizers per pointer ID.

- [x] Define `ArenaState`, `ArenaEvent`, `ArenaEffect`, `RecognizerId`, `MemberDisposition` (`Pending`, `Accepted`, `Rejected`), and `ArenaClosePolicy` (`Hold`, `Sweep`).
- [x] Rules:
  - On `PointerDown(pointer_id)`, collect candidate recognizers along the hit-test path in innermost-to-outermost order.
  - First member to `Accept` wins immediately; all other members receive `Cancel` in deterministic order.
  - When a member `Reject`s, remove it; if exactly one member remains after `Close`, that last member wins automatically.
  - Support `Hold` / `Release` for timed recognizers (double-tap window, long-press deadline) fenced by `hobel::machine::Attempt` tokens so stale timers are ignored.
  - On `NodeUnmounted(key)`, `FocusLost`, or OS `PointerCancel`, immediately reject/cancel affected members and re-evaluate the arena.
- [x] Add `ArenaTrace` records (candidates, slop/timer trigger, winner, losers, reason) emitted when tracing is enabled.

**Tests:**
- Unit tests in `crates/hobel/src/runtime/input/arena_tests.rs` covering: first-accept wins, last-standing wins on sweep, held double-tap timer expiry, stale `Attempt` ignored, unmount mid-competition, and OS pointer cancel.

**Done when:** `arena.rs` passes all pure state-machine unit tests with zero steady-state heap allocations per pointer move.

## Slice 2 — Wire core recognizers into the arena

**Goal:** migrate existing competing input paths onto `GestureArena` without breaking existing `touch_*`, `pointer_*`, and `gesture_*` tests.

- [x] Register built-in recognizer roles: `Tap`, `DoubleTap`, `LongPress`, `Drag(Axis)`, `Scroll(Axis)`, `TextSelect`, `PinchRotate`.
- [x] Enforce touch slop before `Drag` or `Scroll` accepts; ensure `TextSelect` inside a horizontal `Scroll`/pager wins drag when selection handles or drag-select is active.
- [x] Distinguish pen slop where identity is available: Windows `WM_POINTER` and Android `MotionEvent` stylus/eraser contacts (`TouchTool`, `TouchSample`). Non-Windows winit touch routing still reports all contacts as touch in `crates/hobel/src/window/helpers.rs`.
- [x] Move competing mouse ancestor threshold decisions into the arena, reusing the claim machine and preserving selection rules.
- [x] Handle second-finger down: `PinchRotate` claims each pointer and preempts single-finger `Tap`/`LongPress` before they fire. Team membership is captured on the second contact.
- [x] Keep `PointerState` in `RuntimeCore` as the single owner of active arenas (no flat `Runtime` fields).

**Tests:**
- Integration tests covering the five canonical conflict scenarios:
  1. Horizontal carousel inside a vertical scroll view (axis disambiguation).
  2. Text selection inside a horizontal pager (selection never flips pages).
  3. Tap vs double-tap vs long-press on the same element.
  4. Two-finger pinch interrupting an in-progress single-finger touch.
  5. Winning or pending node unmounting mid-gesture.
- Existing `touch_*`, `pointer_*`, and `gesture_*` tests stay green.

**Done when:** all five conflict scenarios and the focused arena, touch, pointer and gesture tests pass with `HOBEL_PAINT_KEEP_STRICT=1`.

## Slice 3 — Platform slop parity and multi-pointer teams

| Host | Timing and movement | Tool source and validation |
|---|---|---|
| Android | `ViewConfiguration` slop, double tap and long press. Invalid values fall back to runtime defaults. | `MotionEvent` tool, pressure, tilt and orientation including history. Compile the native library and Kotlin host together. |
| Windows | `GetDoubleClickTime`. The winit contact exposes no touch-specific hold or drag settings. Retain 8 pt finger, 4 pt pen and 500 ms hold. | `WM_POINTER` pen, pressure when supplied, no eraser or angle fields from winit. Test normalized pressure on a tablet. |
| Linux | Portal or cached KDE/GSettings double-click interval. Keep 8 pt and 500 ms for unidentified contacts. | X11 and Wayland winit touch records carry no tool identity. Do not infer pens from pressure. |
| macOS | AppKit double-click interval, phased trackpad events. | The desktop winit pointer stream has no tablet tool field. Trackpad gestures stay separate from raw touch. |
| UIKit | Runtime double tap and hold defaults of 500 ms. 8 pt finger and 4 pt Pencil. | `UITouch.type` and Pencil samples. Verify foreground loss and subsequent reuse on hardware. |
| Web | winit routes pen as mouse. Browser context menu takes precedence when available with 1.7 s safety timeout. Otherwise retain 500 ms and touch confirmation. | DOM capture supplies current pen identity and pressure. Test mouse after pen and simultaneous independent canvases. |

Check `crates/hobel/src/window/host/create/mod.rs`, `platform/preferences.rs`, `platform/web/input.rs` and `runtime/input/touch.rs` under the same source root. Mouse drag rectangles and trackpad phases do not define radial finger slop.

- [x] Use available host timing and threshold settings. Validate defaults across the hardware matrix before closeout.
- [x] Propagate pen identity where the host exposes a tool type. Confirm the 4 pt pen threshold against device traces.
- [x] Expose a clean public `El` arena-team opt-in for custom widgets (`hobel-kit` sliders, rotary knobs, swipe actions) without exposing raw internal arena plumbing.
- [x] Surface arena resolution logs with `hobel inspect --gestures`.

## What not to do

- Never copy Flutter's Dart class hierarchy of heap-allocated `GestureRecognizer` objects; keep arena entries compact, flat, and enum-driven.
- Never replace `hobel::machine::Attempt` timer fencing with raw wall-clock timestamps.
- Never break mouse hover/wheel/pointer-lock fast paths that do not participate in touch/drag competition.
