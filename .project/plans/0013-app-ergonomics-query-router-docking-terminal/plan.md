---
document:
  type: "plan"
  id: "PLAN-0013"
  title: "App-level ergonomics: bounded query cache, typed router, scoped Kit part theming, docking, and terminal widget"
  description: "Deliver high-leverage app building blocks in hobel-core, hobel, and hobel-kit: pure clock-fed QueryCache + Hobel adapter, typed Router/History, scoped Kit component-part overrides, persistable DockingModel with dual-group IDE tool stripes and maximise/restore, and a Terminal widget over a pluggable TerminalScreen trait."
  status: "draft"
  revision: 4
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-15T12:50:00+01:00"
  created_by: "agent"
  updated_by: "agent"
  changelog:
    - revision: 4
      reason: "Resolved Round 2 review findings on Tx::clock() f64 seconds, existing ScrollBarStyle & hashable part dimensions, nav/machine predictive-back paths, and public hygiene wording"
      changes: ["Converted Tx::clock() / Tx::wake_at() f64 seconds <-> reducer u64 milliseconds and fixed time/page_clock.rs path", "Extended existing hobel_kit::ScrollBarStyle builders rather than duplicating the type and used integer/bits hashable dimensions on part overrides", "Composed existing nav/{machine,view}.rs predictive-back hooks and verified overlays/ file paths"]
---

# App-level ergonomics: bounded query cache, typed router, scoped Kit part theming, docking, and terminal widget

## Outcome

Building a complete desktop, web, or mobile app in Hobel works cleanly out of the box without boilerplate or third-party glue:
- Async data fetching has a bounded, latest-wins, stale-while-revalidate `QueryCache` in `hobel-core` (pure state machine + cooperative cancellation) paired with a thin `hobel` `Tx::clock` / `Tx::wake_at` runner.
- Navigation has a typed `Router<R>` in `hobel-kit` with back/forward history, deep links, `wasm32` History API sync, Android predictive-back policy, and `flight` transition coordination.
- `hobel-kit` exposes typed per-component part overrides (without a CSS cascade), a persistable `DockingModel` + dual-group IDE tool stripes with per-pane maximise/restore, and an optional `Terminal` widget rendering any `TerminalScreen` VT grid.

## Progress

- **Done** — `hobel_core::task`, `hobel_core::Latest<T>`, `hobel_core::machine`, `hobel::flight`, Android predictive-back hooks, `hobel-kit` `SplitPane` + `TabStrip` drag (`crates/hobel-kit/src/shell/`), cached terminal grid.
- **Now** — Slice 1: pure `QueryCache<K, V, E>` in `hobel-core` + `hobel` runner adapter, and 3-unit typed `Router<R>` in `hobel-kit`.
- **Next** — Slice 2: named component-part override structs in `hobel-kit` + bounded overlay dismissal/focus-restoration audit (`evidence/overlay-focus-audit.md`).
- **Later** — Slice 3: persistable `DockingModel` + left/right top/bottom `ToolStripeModel` + per-leaf/tool maximise & restore; Slice 4: `Terminal` widget over a zero-copy `TerminalScreen` reader trait + optional native PTY backend feature.

## Current behavior, entry points, and integration boundary

| Area | Current files |
|---|---|
| Core tasks, machines & clocks | `crates/hobel-core/src/{task,latest,machine}.rs`, `crates/hobel-core/src/time/page_clock.rs` (`hobel-core` has no dependency on `hobel`; `task::spawn` returns `io::Result<()>`, while `Tx::clock(&self) -> f64` and `Tx::wake_at(&mut self, due: f64)` in seconds live up in `crates/hobel/src/el/tx.rs`) |
| Shell, splits, nav & tabs | `crates/hobel-kit/src/shell/{split_pane,tab_strip,sidebar,pane}.rs`, `crates/hobel-kit/src/nav/{machine,view}.rs`, `crates/hobel-kit/src/sortable/` |
| Overlays, scrollbars & headless | `crates/hobel-kit/src/headless/`, `crates/hobel-kit/src/overlays/{dialog,popover,overlay,popup_list,popup_menu}.rs`, `crates/hobel-kit/src/overlays/menu/`, `crates/hobel-kit/src/scroll_bar/style.rs` |
| Tokens & theming | `crates/hobel-kit/src/tokens/`, `themes/opencode/` |
| Predictive back & flight | `crates/hobel/src/flight.rs`, `crates/hobel/src/platform/android/stack.rs` |

- Parallel worktree units edit only their assigned new submodule files (`<= 800` non-test lines, sibling `*_tests.rs` `<= 1,000` lines,capability-shaped subfolders); root `Cargo.toml`, `Cargo.lock`, and shared `lib.rs` sorted `mod` / `pub use` lists land on the `dev` integration branch.
- Any slice adding public app-facing APIs updates `.agents/skills/hobel/` (and `.agents/skills/hobel-mobile/` for predictive-back/router hooks) in the same commit and passes `python3 scripts/check_skills.py .`.

## Slice 1 — Bounded `QueryCache` and typed `Router<R>`

**Goal:** deliver deterministic, zero-idle-work async caching and typed routing without reversing `hobel-core <- hobel <- hobel-kit` layering.

1. **Unit 1A — Pure `QueryCache` (`crates/hobel-core/src/query/`) + `hobel` runner (`crates/hobel/src/query.rs`):**
   - `crates/hobel-core/src/query/{mod,cache,cache_tests}.rs` (zero `hobel` dependency!):
     - Explicit `enum EntryState<V, E>`: `Idle`, `Loading { attempt: Attempt, cancel: CancelToken, stale: Option<V> }`, `Ready { value: V, bytes: usize, fetched_at_ms: u64 }`, `Error { error: E, stale: Option<V> }`.
     - Pure reducer `step(&mut QueryCache<K, V, E>, QueryEvent<K, V, E>, now_ms: u64) -> Effects<QueryEffect<K>>` handling per-key in-flight deduplication, stale-while-revalidate, tag/key invalidation, **mandatory entry-count and byte-budget LRU eviction**, and cooperative `CancelToken` flagging on eviction/drop + `Attempt` fencing so late completions from uncancelled `hobel_core::task::spawn` workers are ignored deterministically.
     - Zero background timers when settled; opt-in refresh deadlines emit `QueryEffect::WakeAt(due_ms)` only while subscribed and active.
   - `crates/hobel/src/query.rs` (+ `query_tests.rs`): thin `Tx` adapter converting `(tx.clock().max(0.0) * 1000.0).round() as u64` into reducer `now_ms` and `QueryEffect::WakeAt(due_ms)` back into `tx.wake_at(due_ms as f64 / 1000.0)` (pausing when window hidden), spawning cooperative tasks via `hobel_core::task::spawn`, and providing an injectable mock fetcher for `TestApp` tests.
2. **Unit 1B — Pure `Router<R>` state & deep links (`crates/hobel-kit/src/nav/router/`):**
   - Plain-Rust `Router<R>` stored inside app state `S` (no global router): stack + nested route segments, typed URL/deep-link `parse` & `format` trait, back/forward history cursor, and `can_pop(&self) -> bool` guard policy.
3. **Unit 1C — Platform & `flight` router bindings (`crates/hobel-kit/src/nav/router_host.rs`, after Unit 1B):**
   - `wasm32` `web_sys::History` `pushState`/`popstate` synchronization (free of `std::fs`), Android predictive-back composition with existing `crates/hobel-kit/src/nav/{machine,view}.rs` and `crates/hobel/src/platform/android/stack.rs` driven by `can_pop()`, and `hobel::flight` shared-element transition coordination.
   - Update `.agents/skills/hobel/` and `.agents/skills/hobel-mobile/` in the integration commit.

**Tests:**
- `hobel-core` pure `cache_tests`: stale `Attempt` rejection after cooperative `CancelToken` cancel, concurrent-read dedup, byte-cap LRU eviction, 0 `WakeAt` effects when settled.
- `hobel` & `hobel-kit` `TestApp` tests (`cargo test -p hobel-core -p hobel -p hobel-kit`; add `HOBEL_ALLOW_NO_GPU=1` + `--features hobel/test-gpu-noop` only on GPU-less containers, running real GPU on GPU hosts) + `cargo check -p hobel-core -p hobel -p hobel-kit --target wasm32-unknown-unknown` + `python3 scripts/check_skills.py .`.

**Done when:** `QueryCache` and `Router<R>` pass native + `wasm32` checks, `TestApp` tests confirm `0` settled idle frames, and skill checks pass.

## Slice 2 — Scoped `Kit` part overrides and bounded overlay focus/dismissal audit

**Goal:** allow design-system crates (`hobel-fluent`, `hobel-islands`) to skin `hobel-kit` controls cleanly without CSS cascades or widget forks, and close any nested overlay focus/dismissal gaps.

1. **Unit 2A — Named part-override structs (`crates/hobel-kit/src/tokens/parts.rs` + control builders):**
   - Extend existing `hobel_kit::ScrollBarStyle` (`crates/hobel-kit/src/scroll_bar/style.rs:90–99`) with any missing builder methods and `Hash`/`Eq` support, and add `Copy + Eq + Hash` part-override structs (`InputPartStyle`, `TabPartStyle`, `ButtonPartStyle`, `PopupListPartStyle`) storing dimensions in integer quarter-points (`u16`, avoiding raw `f32: !Hash`) and defaulting to `Kit` semantic tokens via builder methods (never adding public fields to `AGENTS.md`'s literal-constructed structs).
2. **Unit 2B — Bounded overlay dismissal & focus-restoration audit (`evidence/overlay-focus-audit.md` + `crates/hobel-kit/src/overlays/`):**
   - Audit `headless/{dismiss,popover,drawer,roving}.rs` and `overlays/{dialog.rs,popover.rs,overlay.rs,popup_list.rs,popup_menu.rs,menu/}` (`Tooltip` in `overlay.rs`), record concrete findings in `evidence/overlay-focus-audit.md`, consolidate shared Escape-stack / outside-press / `focus_return` helpers, and add regression tests for: popover inside modal dialog, submenu inside context menu, and focus restoration when a trigger unmounts or moves.
**Tests:**
- `cargo test -p hobel-kit` (part-override memo-hash stability + nested overlay Escape/outside-press/focus-restore matrix) + `cargo check -p hobel-kit --target wasm32-unknown-unknown` + `python3 scripts/check_skills.py .`.

**Done when:** design-system crates can skin the five control families purely via builder overrides, `evidence/overlay-focus-audit.md` has zero open findings, and nested overlay tests pass.

## Slice 3 — Persistable `DockingModel` and IDE tool stripes (sparse)

- Build `DockingModel` / `DockNode` (`Split`, `Tabs`, `Leaf`) and `ToolStripeModel` in `crates/hobel-kit/src/shell/docking/` composing existing `SplitPane`, `TabStrip` drag, and `SortableList`.
- Support left and right vertical tool stripes partitioned into `Top` and `Bottom` groups (`StripeSlot::{LeftTop, LeftBottom, RightTop, RightBottom}`), drag-and-drop of tool icons across all four groups and intra-group reordering (binding each tool window to its group's dock slot: left pane, bottom pane, right pane, or right-bottom split), and stay-collapsed-on-switch vs reopen policy.
- Support 5-zone (`Left`, `Right`, `Top`, `Bottom`, `Center`) tab drop targets with visual previews, tear-off/re-dock, keyboard pane cycling, per-leaf and per-tool-window **maximise and exact restore** (filling the content stage as one pane and restoring prior split ratios, open states, and active tabs on `Esc` or `Restore`), `reset_to_defaults()`, and `serde`-serializable layout state free of `std::fs` / `PathBuf`.

## Slice 4 — First-party `Terminal` widget with pluggable `TerminalScreen` (sparse)

- Define a zero-copy `TerminalScreen` cell-grid reader trait in `crates/hobel-kit/src/terminal/` mapping VT cell rows, damage ranges, cursor state, and selection onto Hobel's cached terminal grid and AccessKit text bridge so callers with an existing headless VT parser drive `Terminal` directly without linking a second VT engine.
- Provide an optional local backend (`rio-vt` or `alacritty_terminal` + `portable-pty` on native targets) behind a non-default Cargo feature, supporting scrollback, reflow, selection/copy/paste, bracketed paste, focus reporting, and custom stream backends.

## What not to do

- Never add a `hobel-core -> hobel` edge, a global signal/hook runtime, or a CSS cascade, and never add public fields to Hobel's literal-constructed structs.
- Never allow unbounded query caches, UI-thread file I/O, or idle background timers.
- Run the staged-diff public-repository hygiene check from root `AGENTS.md` before every commit and keep out personal paths, machine names, session IDs, and private repo names.
