---
document:
  type: "plan"
  id: "PLAN-0013"
  title: "App-level ergonomics: bounded query cache, typed router, scoped Kit part theming, docking, and terminal widget"
  description: "Deliver high-leverage app building blocks in hobel-core and hobel-kit: bounded latest-wins QueryCache, typed Router/History, scoped Kit component-part overrides, persistable DockingModel, and a first-party Terminal widget."
  status: "draft"
  revision: 1
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-10T14:52:18+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Initial plan derived from RES-ui-framework-landscape-2026 (Freya, Floem, Dioxus, Vizia 0.3, Zgui primitives)"
      changes: ["Created PLAN-0013 covering QueryCache, typed Router, scoped Kit theming, DockingModel, and Terminal widget"]
---

# App-level ergonomics: bounded query cache, typed router, scoped Kit part theming, docking, and terminal widget

## Outcome

Building a complete desktop, web, or mobile app in Hobel works cleanly out of the box without boilerplate or third-party glue:
- Async data fetching has a bounded, latest-wins, stale-while-revalidate `QueryCache` with mockable test backends.
- Navigation has a typed `Router` with back/forward history, deep links, predictive-back policy, and `flight` transition coordination.
- `hobel-kit` exposes typed per-component part overrides (without a CSS cascade), a persistable `DockingModel` for IDE/workbench layouts, and an optional first-party `Terminal` widget.

## Progress

- **Done** — `hobel_core::task`, `hobel_core::Latest<T>`, `hobel::machine::Attempt`, `hobel::flight`, Android predictive-back hooks, `hobel-kit` `SplitPane` + `TabStrip` drag (`crates/hobel-kit/src/shell/`), terminal-oriented `grid`.
- **Now** — Slice 1: bounded `QueryCache<K, V, E>` in `hobel-core` and typed `Router<R>` in `hobel-kit`.
- **Next** — Slice 2: scoped typed component-part overrides in `hobel-kit` + headless interaction primitive audit (dismissal, focus restoration, exit presence).
- **Later** — Slice 3: persistable `DockingModel` workspace container; Slice 4: optional `hobel-terminal` / `hobel-kit` terminal widget over `rio-vt` + `portable-pty` + Hobel's terminal grid.

## Current behavior and entry points

| Area | Current files |
|---|---|
| Async tasks & latest-wins | `crates/hobel-core/src/task.rs`, `crates/hobel-core/src/latest.rs`, `crates/hobel-core/src/machine.rs` |
| Shell, splits & tabs | `crates/hobel-kit/src/shell/{split_pane,tab_strip,sidebar,pane}.rs`, `crates/hobel-kit/src/nav.rs` |
| Overlays & headless primitives | `crates/hobel-kit/src/headless/`, `crates/hobel-kit/src/overlays/` |
| Tokens & theming | `crates/hobel-kit/src/tokens/`, `themes/opencode/` |
| Predictive back & flight | `crates/hobel/src/flight.rs`, `crates/hobel/src/platform/android/stack.rs` |

## Slice 1 — Bounded `QueryCache` and typed `Router`

**Goal:** give apps a boring, predictable, testable standard layer for async data and navigation that respects Hobel's plain-state `S`, virtual clock, and zero-idle-work rules.

- [ ] **`QueryCache` (`crates/hobel-core/src/query.rs`):**
  - Built on `task::spawn`, `Latest`/`Attempt` fencing, and `Tx::clock` (no wall-clock drift in tests).
  - Explicit state enum per key: `Idle`, `Loading { attempt, stale: Option<V> }`, `Ready { value: V, fetched_at }`, `Error { error: E, stale: Option<V> }`.
  - Per-key in-flight deduplication, stale-while-revalidate, manual/tag invalidation, cancellation on drop, and mandatory **entry count + byte size caps** (LRU eviction).
  - Zero background polling by default; opt-in refresh intervals stop when unsubscribed or window hidden.
  - Injectable sync/async mock provider for deterministic `TestApp` tests.
- [ ] **`Router<R>` (`crates/hobel-kit/src/nav/router.rs`):**
  - Plain-Rust state stored inside `S` (no hidden global router): stack/nested routes, typed URL/deep-link parse & format, back/forward history, `can_pop` policy exposed ahead of time for Android predictive-back (`PopScope` contract), web History API sync on `wasm32`, and `flight` shared-element handoff.

**Tests:**
- `hobel-core` query tests: stale-response rejection via `Attempt`, dedup of concurrent reads, byte-cap eviction, mock backend, 0 idle ticks when settled.
- `hobel-kit` router tests: deep-link round-trip, guarded back blocking predictive-back, forward-stack truncation on push.

**Done when:** an example app uses `QueryCache` + `Router` with full deterministic `TestApp` coverage and 0 idle frames.

## Slice 2 — Scoped `Kit` part theming and headless interaction primitive audit

**Goal:** make `hobel-kit` components easy to customize per-part (inspired by Floem's `StyleClass` without a CSS cascade) and ensure overlay/focus/presence primitives are cleanly composable (inspired by Zgui's `zgui-ui-primitives`).

- [ ] Define small typed part-override structs on high-traffic `hobel-kit` controls (e.g., `ScrollBarStyle { track, thumb, thumb_hover }`, `InputStyle { container, border_focus, placeholder, selection }`, `TabStyle`) that default to `Kit` semantic tokens and accept local overrides via builder methods.
- [ ] Audit `crates/hobel-kit/src/headless/` and `overlays/` for duplicated dismissal, focus-trap/restoration, roving-focus, and exit-presence logic; consolidate into clean reusable headless helpers with regression tests for nested popovers inside dialogs and focus restoration on unmount.
- [ ] Benchmark `Tracked<T>` / `region` / `memo` on a realistic multi-pane screen; only add Vizia-0.3-style field-projection helpers if profiling shows ergonomic or rebuild friction.

**Tests:**
- Nested modal + popover + tooltip dismissal and focus-restoration tests in `crates/hobel-kit/src/overlays/`.

**Done when:** themes and apps can style component sub-parts cleanly in Rust without forking widgets, and nested overlay focus/dismissal passes every contract test.

## Slice 3 — Persistable `DockingModel` workspace (sparse)

- Build `DockingModel` / `DockNode` (`Split`, `Tabs`, `Leaf`) in `crates/hobel-kit/src/shell/docking.rs` atop existing `SplitPane` and `TabStrip` drag.
- Support edge/center/tab drop-zone previews, tear-off/re-dock, keyboard pane cycling, and serializable layout state (compatible with `PLAN-0008` restoration and user prefs).

## Slice 4 — First-party `Terminal` widget (sparse)

- Evaluate `rio-vt` (or `alacritty_terminal`) + `portable-pty` behind an optional feature/crate (`hobel-terminal` or `hobel-kit/terminal`), mapping VT cell rows directly onto Hobel's existing cached terminal grid and AccessKit text support.
- Support scrollback, reflow on resize, selection/copy/paste, bracketed paste, focus reporting, and custom non-PTY stream backends (for agent logs / SSH / serial).

## What not to do

- Never introduce a global signal/hook runtime or CSS cascade to power `QueryCache`, `Router`, or `Kit` part overrides.
- Never allow unbounded query caches or default background refetch timers while idle.
- Never duplicate `SplitPane` or `TabStrip` internals inside `DockingModel`; compose the existing primitives.
