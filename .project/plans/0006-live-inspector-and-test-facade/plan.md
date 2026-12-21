---
document:
  type: "plan"
  id: "PLAN-0006"
  title: "Live idle-safe inspector, frame timeline, and semantic TestApp ergonomics"
  description: "Add a local-only live inspector socket with click-to-pick, box/style/a11y/reuse inspection, bounded frame timeline, and extend TestApp with semantic role/name queries and diagnostic settling."
  status: "draft"
  revision: 9
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-21T10:08:00+01:00"
  created_by: "nukii"
  updated_by: "agent"
  changelog:
    - revision: 9
      reason: "Complete native inspection and temporary paint previews"
      changes: ["Record the UI, source provenance, frame correlation, preview scope and Windows checks"]
---

# Live idle-safe inspector, frame timeline, and semantic TestApp ergonomics

## Outcome

Developers and coding agents can attach to any running debug Hobel window over a local-only socket to inspect the live keyed element tree, click-to-pick elements with overlay wireframes, view Taffy box model / computed styles / AccessKit semantics / paint-reuse status, scrub a bounded frame timeline answering "why did this frame run?", and write concise Rust widget tests using semantic `role`/`name`/key selectors with diagnostic settling.

Out of the box: zero runtime cost when no inspector is attached, **idle-safe sampling** (attaching the inspector never prevents an idle window from settling to 0 GPU submissions), and full parity between the live inspector JSON schema and headless `--tree`/`--trace`.

## Progress

- **Done** — Headless `--tree`, `--snap`, `--trace`, `--script`, `crates/hobel/src/tooling/perf_warn/`, `crates/hobel/src/tooling/interaction/`, and `crates/hobel/src/test_harness/mod.rs` (`TestApp`).
- **Done** — Slices 1 and 2. `HOBEL_INSPECT=1` enables a per-window listener. Socket workers wake the event loop without asking for a frame on reads. `hobel inspect` supports picking, highlighting, motion scaling, frame recording, screenshot/burst capture, JSON script flows, and Android (`adb forward`) / iOS (`usbmuxd`/`iproxy`) USB tunnels. `TestApp` resolves names and actions by accessibility identity, including duplicate keys, and handles rotated clips.
- **Done** — Slice 3. `hobel inspect --ui` shares the authenticated client and opens a native window. Capture refreshes the image and tree on demand. Record and Stop collect bounded frame data without requesting redraws. Encoded frame reports supply the optional `hobel-perf` sequence and timing split.
- **Done** — Slice 4. The canonical tree carries `source` and AccessKit details by identity. Style offers a single session-owned fill preview, Reset and Copy diff. Closing the client clears previews, overlays and motion overrides.

## Verification

- `cargo test -p hobel --lib -- inspector test::query_tests elements_and_nodes_stay_small` covers loopback, credentials, idle reads, frame caps, semantics, source and preview lifetime.
- `cargo test -p hobel-cli --lib` covers UI option conflicts, path-specific wire requests, high-DPI picking, property tabs, timeline selection and zoom.
- On Windows, attach to `hello`, record the switch and click the knob in a fresh capture. Check the source, change the fill and reset it. The [Windows capture](evidence/hello-inspector.png) shows the selected knob and the recorded frames. Reset and disconnect each restored the original color. Redraw and present counters stayed at six across 31 idle seconds, including a keepalive. The headless tree reported the same switch path, source and AccessKit name.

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

- [x] Add `crates/hobel/src/inspector/` (`protocol.rs`, `server.rs`, `probe.rs`, `tests.rs`), gated on desktop debug builds or the `tooling` feature. Register it from `runtime.rs`.
- [x] Define versioned JSON messages:
  - Requests: `Snapshot`, `PickAt { x, y }`, `Highlight { key: Option<Key> }`, `Hover { key: Option<Key> }`, `SetMotionScale { scale: f32 }`, `RecordFrames { enabled: bool, max_frames: usize }`, `GetFrame { index: usize }`.
  - Responses/Events: `TreeSnapshot` (key, parent/children, bounds, clip, Taffy box model margin/border/padding/content, computed style summary, AccessKit role/name/states, paint-reuse kept/rebuilt reason, active springs), `PickedNode`, `FrameRecord` (timestamp, cause: input/timer/spring/live/poll, stage timings, rebuilt/laid-out/repainted counts).
- [x] Implement Zgui's **self-observation fixed-point** in `probe.rs`:
  - Sample nothing when zero clients are connected.
  - Diff structural snapshots before publishing; never emit a new frame solely because a timing counter ticked.
  - Bound frame recording by both `max_frames` (default 240) and byte budget (default 8 MiB ring buffer).
- [x] Draw highlight/hover wireframes in the inspected window's overlay pass when requested, clearing cleanly on client disconnect.
- [x] Add `hobel inspect` in `crates/hobel-cli/` to connect to a running app and print JSON.

**Tests:**
- Unit tests in `inspector/tests.rs`: idle window stays at 0 ticks/submits while inspector is connected; ring buffer respects frame and byte caps; `PickAt` resolves layered hit order; disconnect clears highlight overlay.

**Done when:** an agent or CLI can attach to a running Hobel example, query `Snapshot` and `PickAt`, record a bounded animation burst, and observe 0 idle redraws once motion settles.

## Slice 2 — Semantic `TestApp` query facade and diagnostic settling

**Goal:** make in-process Rust UI tests as concise and accessibility-first as Freya's `TestingRunner` and Flutter's `WidgetTester`, backed by Hobel's deterministic virtual clock.

- [x] Extend `crates/hobel/src/test_harness/` with `query.rs`:
  - Selectors: `By::key`, `By::role`, `By::role_and_name`, `By::text`, `By::predicate`, plus scoped `.within(parent)` descendant queries.
  - Multiplicity assertions: `one()` (fails with full candidate dump if 0 or >1 matches), `first()`, `all()`, `count()`, `absent()`.
  - Visibility filter by default (skipping clipped-out or zero-opacity nodes), with `.include_hidden()` opt-in.
- [x] Pair `click(By::...)` and `invoke_a11y_action(selector, action, data)` with `drag(from, to, steps)`, `type_text(...)` and `press_key(...)`.
- [x] Add `pump_and_settle(max_duration)`: on timeout, return a structured error listing active spring keys, pending timer deadlines and animation loops.
- [x] Add adversarial contract tests covering pointer capture transfer/loss, unmounted drag targets, modal focus trapping, and layered hit ordering.

**Tests:**
- `cargo test -p hobel --lib -- inspector test::query_tests` runs the socket, query, visibility and diagnostic-settle tests.

**Done when:** a test can drive a multi-step UI flow purely through semantic `By::role_and_name` selectors and get an actionable failure dump when a button is missing, duplicated, or an animation never settles.

## Slice 3 — Interactive inspector UI window and frame timeline

- [x] Build a Hobel-native inspector app (reusable second window or standalone `hobel inspect --ui` process) with:
  - Split tree view + live/captured screenshot overlay with click-to-pick correlation (Floem style).
  - Property tabs: Box Model, Style, Accessibility, Paint/Reuse, Active Springs.
  - Zoomable frame timeline bar chart linked to `FrameRecord` causes and `hobel-perf` spans.
  - Motion-scale slider (0.1x–1.0x) and repaint/layout flash toggles.

## Slice 4 — Source provenance and non-destructive live edits

- [x] Capture optional `#[track_caller]` `file:line` provenance on `El` nodes in debug/tooling builds (zero overhead in release).
- [x] Allow temporary non-destructive style/token tweaks in the inspector that reset cleanly on reload or export as a copyable diff.

## What not to do

- Never bind the inspector socket to `0.0.0.0` or accept unauthenticated remote connections (avoid Freya/Dioxus exposure flaws).
- Never allow inspector sampling to keep an idle app redrawing or allocate per-frame in release builds.
- Never duplicate `--tree`/`--trace` schemas; share one canonical data model.
- Never replace Hobel's virtual clock with real-time `std::thread::sleep` polling in `TestApp`.
