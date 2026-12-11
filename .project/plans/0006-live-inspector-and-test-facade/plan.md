---
document:
  type: "plan"
  id: "PLAN-0006"
  title: "Live idle-safe inspector, frame timeline, and semantic TestApp ergonomics"
  description: "Add a local-only live inspector socket with click-to-pick, box/style/a11y/reuse inspection, bounded frame timeline, and extend TestApp with semantic role/name queries and diagnostic settling."
  status: "draft"
  revision: 5
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-11T08:16:26+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 5
      reason: "Record the Unix inspector client"
      changes: ["Added a Unix CLI client for compatible local sockets; the Hobel server and non-Unix transport remain open"]
---

# Live idle-safe inspector, frame timeline, and semantic TestApp ergonomics

## Outcome

Developers and coding agents can attach to any running debug Hobel window over a local-only socket to inspect the live keyed element tree, click-to-pick elements with overlay wireframes, view Taffy box model / computed styles / AccessKit semantics / paint-reuse status, scrub a bounded frame timeline answering "why did this frame run?", and write concise Rust widget tests using semantic `role`/`name`/key selectors with diagnostic settling.

Out of the box: zero runtime cost when no inspector is attached, **idle-safe sampling** (attaching the inspector never prevents an idle window from settling to 0 GPU submissions), and full parity between the live inspector JSON schema and headless `--tree`/`--trace`.

## Progress

- **Done** — Headless `--tree`, `--snap`, `--trace`, `--script`, `crates/hobel/src/tooling/perf_warn/`, `crates/hobel/src/tooling/interaction/`, and `crates/hobel/src/test_harness/mod.rs` (`TestApp`).
- **Partial** — A Unix CLI client can query compatible local sockets. The Hobel server, runtime lifecycle, overlay and non-Unix client remain open.
- **Partial** — Element selectors, scoped queries, visibility filtering, interaction helpers, accessible names for uniquely keyed nodes, and active loop, track and timer diagnostics in `crates/hobel/src/test_harness/query.rs`. Contract tests cover modal focus, layered hits, clipping, capture transfer and drag cancellation and pass with an unoptimized diagnostic profile; optimized test builds timed out. Semantic identity for unkeyed and duplicate-key nodes and correct rotated-clip filtering remain open.
- **Now** — Slice 1: local-only inspector server protocol and idle-safe snapshot/pick hooks.
- **Next** — Slice 2: semantic `TestApp` query/assertion facade and diagnostic `pump_and_settle`.
- **Later** — Slice 3: inspector UI window / CLI client with screenshot correlation and frame timeline; Slice 4: live non-destructive property tweaking and source-location provenance.

## Current behavior and entry points

| Area | Current files |
|---|---|
| Headless tree & trace | `crates/hobel/src/tooling/trace.rs`, `crates/hobel/src/tooling/headless/capture.rs`, `crates/hobel/src/tooling/interaction/frame.rs` |
| Perf & idle warnings | `crates/hobel/src/tooling/perf_warn/idle.rs`, `crates/hobel/src/tooling/perf_warn/commits.rs` |
| Paint reuse & runtime state | `crates/hobel/src/runtime.rs` (`RuntimeCore`: `tree`, `hit`, `paint`, `motion`, `host`) |
| Test harness | `crates/hobel/src/test_harness/mod.rs` (`TestApp`, `MAX_SETTLE_FRAMES = 300`), `crates/hobel/src/test_harness/a11y.rs` |
| CLI entry | `crates/hobel-cli/src/main.rs`, `crates/hobel-cli/src/args/mod.rs` |

## Slice 1 — Local-only idle-safe inspector protocol

**Goal:** expose a versioned, opt-in local inspector server (Unix domain socket on Unix, localhost loopback TCP with per-process random bearer token on Windows/fallback) that reports snapshots and frame events without keeping the app awake.

- [ ] Add `crates/hobel/src/inspector/` (`protocol.rs`, `server.rs`, `probe.rs`, `tests.rs`), gated on debug builds or the `tooling` feature. Register it from `runtime.rs` without extending the over-cap library entry point.
- [ ] Define versioned JSON messages:
  - Requests: `Snapshot`, `PickAt { x, y }`, `Highlight { key: Option<Key> }`, `Hover { key: Option<Key> }`, `SetMotionScale { scale: f32 }`, `RecordFrames { enabled: bool, max_frames: usize }`, `GetFrame { index: usize }`.
  - Responses/Events: `TreeSnapshot` (key, parent/children, bounds, clip, Taffy box model margin/border/padding/content, computed style summary, AccessKit role/name/states, paint-reuse kept/rebuilt reason, active springs), `PickedNode`, `FrameRecord` (timestamp, cause: input/timer/spring/live/poll, stage timings, rebuilt/laid-out/repainted counts).
- [ ] Implement Zgui's **self-observation fixed-point** in `probe.rs`:
  - Sample nothing when zero clients are connected.
  - Diff structural snapshots before publishing; never emit a new frame solely because a timing counter ticked.
  - Bound frame recording by both `max_frames` (default 240) and byte budget (default 8 MiB ring buffer).
- [ ] Draw highlight/hover wireframes in the inspected window's overlay pass when requested, clearing cleanly on client disconnect.
- [ ] Add `hobel inspect` subcommand in `crates/hobel-cli/` that connects to a running app and prints/streams JSON (for agents) or launches the inspector UI (Slice 3).

**Tests:**
- Unit tests in `inspector/tests.rs`: idle window stays at 0 ticks/submits while inspector is connected; ring buffer respects frame and byte caps; `PickAt` resolves layered hit order; disconnect clears highlight overlay.

**Done when:** an agent or CLI can attach to a running Hobel example, query `Snapshot` and `PickAt`, record a bounded animation burst, and observe 0 idle redraws once motion settles.

## Slice 2 — Semantic `TestApp` query facade and diagnostic settling

**Goal:** make in-process Rust UI tests as concise and accessibility-first as Freya's `TestingRunner` and Flutter's `WidgetTester`, backed by Hobel's deterministic virtual clock.

- [ ] Extend `crates/hobel/src/test_harness/` with `query.rs`:
  - Selectors: `By::key`, `By::role`, `By::role_and_name`, `By::text`, `By::predicate`, plus scoped `.within(parent)` descendant queries.
  - Multiplicity assertions: `one()` (fails with full candidate dump if 0 or >1 matches), `first()`, `all()`, `count()`, `absent()`.
  - Visibility filter by default (skipping clipped-out or zero-opacity nodes), with `.include_hidden()` opt-in.
- [ ] Add interaction helpers on `TestApp`: `click(By::...)`, `drag(from, to)`, `type_text(...)`, `press_key(...)`, `invoke_a11y_action(By::..., action)`.
- [ ] Upgrade `settle()` / add `pump_and_settle(max_duration)`: on timeout, return a structured error listing every active spring key, pending timer deadline, or animation loop that prevented settling.
- [ ] Add adversarial contract tests covering pointer capture transfer/loss, unmounted drag targets, modal focus trapping, and layered hit ordering.

**Tests:**
- `cargo test -p hobel test_harness` passes all query, uniqueness-failure, visibility, and diagnostic-settle tests.

**Done when:** a test can drive a multi-step UI flow purely through semantic `By::role_and_name` selectors and get an actionable failure dump when a button is missing, duplicated, or an animation never settles.

## Slice 3 — Interactive inspector UI window and frame timeline (sparse)

- Build a Hobel-native inspector app (reusable second window or standalone `hobel inspect --ui` process) with:
  - Split tree view + live/captured screenshot overlay with click-to-pick correlation (Floem style).
  - Property tabs: Box Model, Style, Accessibility, Paint/Reuse, Active Springs.
  - Zoomable frame timeline bar chart linked to `FrameRecord` causes and `hobel-perf` spans.
  - Motion-scale slider (0.1x–1.0x) and repaint/layout flash toggles.

## Slice 4 — Source provenance and non-destructive live edits (sparse)

- Capture optional `#[track_caller]` `file:line` provenance on `El` nodes in debug/tooling builds (zero overhead in release).
- Allow temporary non-destructive style/token tweaks in the inspector that reset cleanly on reload or export as a copyable diff.

## What not to do

- Never bind the inspector socket to `0.0.0.0` or accept unauthenticated remote connections (avoid Freya/Dioxus exposure flaws).
- Never allow inspector sampling to keep an idle app redrawing or allocate per-frame in release builds.
- Never duplicate `--tree`/`--trace` schemas; share one canonical data model.
- Never replace Hobel's virtual clock with real-time `std::thread::sleep` polling in `TestApp`.
