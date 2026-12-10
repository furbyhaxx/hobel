---
document:
  type: "plan"
  id: "PLAN-0007"
  title: "Unified gesture arbitration (GestureArena) for nested pointer and touch interactions"
  description: "Introduce a deterministic per-pointer gesture arena state machine to resolve conflicts between nested scroll views, drags, carousels, text selection, taps, long-presses, and pinch/rotate."
  status: "draft"
  revision: 4
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-10T19:13:43+01:00"
  created_by: "nukii"
  updated_by: "orchestrator"
  changelog:
    - revision: 4
      reason: "Track per-pointer arena prototype progress"
      changes: ["Add independent pointer lifecycles and unmount dispatch; pure tests pass in isolation, runtime wiring and Cargo validation remain open"]
---

# Unified gesture arbitration (GestureArena) for nested pointer and touch interactions

## Outcome

Nested interactive controls — horizontal carousels inside vertical lists, text selection inside pagers, swipe-to-dismiss rows inside scroll views, tap vs double-tap vs long-press vs drag, and two-finger pinch interrupting a single-finger drag — resolve cleanly without fighting or firing conflicting handlers. Every gesture resolution is deterministic on Hobel's virtual clock and traceable in `--trace` and the live inspector.

## Progress

- **Done** — Existing pointer/touch/gesture routing in `crates/hobel/src/runtime/input/{touch.rs,touch_machine.rs,gesture.rs,pointer/claim.rs,pointer/drag.rs,pointer/press.rs}`.
- **Now** — Slice 1: test-only arena prototype includes independent pointer lifecycles and transition tests passing in isolation; register the production module, finish tracing, and validate the Cargo test target. Held closure waits for an explicit sweep; candidate and timer transitions emit trace records.
- **Next** — Slice 2: wire scroll, drag, tap/double-tap/long-press, text selection, and pinch recognizers into the arena.
- **Later** — Slice 3: multi-pointer teams, platform-specific slop tuning (iOS/Android/desktop), and trace/inspector diagnostics.

## Current behavior and entry points

| Area | Current files |
|---|---|
| Touch & hold state machine | `crates/hobel/src/runtime/input/touch.rs`, `crates/hobel/src/runtime/input/touch_machine.rs` |
| Pointer claims & drag axis lock | `crates/hobel/src/runtime/input/pointer/claim.rs`, `crates/hobel/src/runtime/input/pointer/drag.rs`, `crates/hobel/src/runtime/input/pointer/claims_drag_axis_tests.rs` |
| Phased gestures (pinch/rotate/touch wheel) | `crates/hobel/src/runtime/input/gesture.rs`, `crates/hobel/src/runtime/input/touch_pinch_tests.rs` |
| Selection & scroll | `crates/hobel/src/runtime/selection/`, `crates/hobel/src/runtime/scroll/touch.rs` |
| Platform touch input | `crates/hobel/src/platform/ios/touch.rs`, `crates/hobel/src/platform/android/touch.rs`, `crates/hobel/src/platform/win32/touch_input.rs` |

Today, pointer claims, touch drag-axis locks, touch holds, and phased gestures are handled by separate ad-hoc mechanisms. Composing nested recognizers (e.g., selectable text inside a horizontal pager inside a vertical scroll view) requires fragile special cases.

## Slice 1 — Pure `GestureArena` state machine

**Goal:** build a zero-allocation-steady-state `hobel::machine` arena under `crates/hobel/src/runtime/input/arena.rs` that arbitrates competing recognizers per pointer ID.

- [ ] Define `ArenaState`, `ArenaEvent`, `ArenaEffect`, `RecognizerId`, `MemberDisposition` (`Pending`, `Accepted`, `Rejected`), and `ArenaClosePolicy` (`Hold`, `Sweep`).
- [ ] Rules:
  - On `PointerDown(pointer_id)`, collect candidate recognizers along the hit-test path in innermost-to-outermost order.
  - First member to `Accept` wins immediately; all other members receive `Cancel` in deterministic order.
  - When a member `Reject`s, remove it; if exactly one member remains after `Close`, that last member wins automatically.
  - Support `Hold` / `Release` for timed recognizers (double-tap window, long-press deadline) fenced by `hobel::machine::Attempt` tokens so stale timers are ignored.
  - On `NodeUnmounted(key)`, `FocusLost`, or OS `PointerCancel`, immediately reject/cancel affected members and re-evaluate the arena.
- [ ] Add `ArenaTrace` records (candidates, slop/timer trigger, winner, losers, reason) emitted when tracing is enabled.

**Tests:**
- Unit tests in `crates/hobel/src/runtime/input/arena_tests.rs` covering: first-accept wins, last-standing wins on sweep, held double-tap timer expiry, stale `Attempt` ignored, unmount mid-competition, and OS pointer cancel.

**Done when:** `arena.rs` passes all pure state-machine unit tests with zero steady-state heap allocations per pointer move.

## Slice 2 — Wire core recognizers into the arena

**Goal:** migrate existing competing input paths onto `GestureArena` without breaking existing `touch_*`, `pointer_*`, and `gesture_*` tests.

- [ ] Register built-in recognizer roles: `Tap`, `DoubleTap`, `LongPress`, `Drag(Axis)`, `Scroll(Axis)`, `TextSelect`, `PinchRotate`.
- [ ] Enforce touch slop thresholds (distinguishing mouse vs touch vs pen) before `Drag` or `Scroll` accepts; ensure `TextSelect` inside a horizontal `Scroll`/pager wins drag when selection handles or drag-select is active.
- [ ] Handle second-finger down: `PinchRotate` enters the multi-pointer team and preempts single-finger `Tap`/`LongPress` before they fire.
- [ ] Keep `PointerState` in `RuntimeCore` as the single owner of active arenas (no flat `Runtime` fields).

**Tests:**
- Integration tests covering the five canonical conflict scenarios:
  1. Horizontal carousel inside a vertical scroll view (axis disambiguation).
  2. Text selection inside a horizontal pager (selection never flips pages).
  3. Tap vs double-tap vs long-press on the same element.
  4. Two-finger pinch interrupting an in-progress single-finger touch.
  5. Winning or pending node unmounting mid-gesture.
- Existing `touch_*`, `pointer_*`, and `gesture_*` tests stay green.

**Done when:** all five conflict scenarios and all existing input tests pass with `HOBEL_PAINT_KEEP_STRICT=1`.

## Slice 3 — Platform slop parity and multi-pointer teams (sparse)

- Tune slop, double-tap, and long-press defaults from OS settings on macOS, Windows, Linux, iOS, Android, and web.
- Expose a clean public `El` gesture-priority / arena-team opt-in for custom widgets (`hobel-kit` sliders, rotary knobs, swipe actions) without exposing raw internal arena plumbing.
- Surface arena resolution logs in `PLAN-0006`'s live inspector.

## What not to do

- Never copy Flutter's Dart class hierarchy of heap-allocated `GestureRecognizer` objects; keep arena entries compact, flat, and enum-driven.
- Never replace `hobel::machine::Attempt` timer fencing with raw wall-clock timestamps.
- Never break mouse hover/wheel/pointer-lock fast paths that do not participate in touch/drag competition.
