---
document:
  type: "research"
  id: "RES-ui-framework-landscape-2026"
  title: "Cross-Framework Research: Dioxus Native, Freya, Floem, Vizia, Zgui, and Flutter vs Hobel"
  description: "Comparative source and documentation analysis of six UI frameworks as of December 2026 to identify capabilities worth adapting, porting, absorbing, or stealing into Hobel."
  status: "published"
  revision: 1
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-10T14:52:18+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Initial cross-framework research synthesis for Hobel roadmap decisions"
      changes: ["Created RES-ui-framework-landscape-2026 covering Dioxus Native, Freya, Floem, Vizia, Zgui, and Flutter"]
---

# Cross-Framework Research vs Hobel (December 2026)

## Scope and evidence

All six frameworks were inspected on **2026-12-10** via source clones, crates.io metadata, and official release documentation:

| Framework | Inspected version / ref | License | Core stack |
|---|---|---|---|
| **Dioxus Native** | `dioxus-native` 0.7.10 / `v0.8.0-alpha.4`; Blitz `v0.3.0-beta.6` (`stylo` 0.24, `anyrender` 0.15, `wgpu` 30) | MIT OR Apache-2.0 | Virtual DOM + `blitz-dom` (Stylo + Taffy + Parley) + `anyrender` + `dx` CLI / `subsecond` / `manganis` |
| **Freya** | `freya` 0.5.4 / `v0.6.0-alpha.4` (`c0b86554`) | MIT | Plain Rust components (removed Dioxus in 0.4) + `torin` layout + `ragnarok` events + Skia (`freya-engine`) |
| **Floem** | `floem` 0.2.0 (crates.io) / `main` `26f8544e` | MIT | Fine-grained signals (`floem_reactive`) + typed CSS-like style system + Taffy + Vger/Vello/Skia/tiny-skia |
| **Vizia** | `vizia` 0.4.0 (crates.io) / `main` `dd5182a8` (unreleased 0.5.0); 0.3.0 lenses; `morphorm`; `vizia-plug` | MIT | ECS entity/property stores + signals (0.4+, replaced 0.3 lenses) + CSS cascade + Morphorm + Skia + `vizia_baseview` |
| **Zgui** (`zortax/zgui`) | `zgui` 0.1.0 (crates.io) / `main` `e5ee44fb` | Apache-2.0 | `reactive_graph` signals + `view!` macro + Stylo CSS + `cephal` layout + Parley + `wgpu`/Vello |
| **Flutter** | 3.47–3.50 (Nov 2026) | BSD-3-Clause | Dart widget/element/render-object trees + Slivers + GestureArena + Impeller + DevTools |

This is a **source and documentation analysis**, not a cross-framework benchmark or live device validation. No performance winner is claimed without paired measurements.

Classification meanings:
- **Adapt**: implement the idea in Hobel's own architecture.
- **Port**: selectively translate a bounded algorithm or test vectors after license/provenance review.
- **Absorb**: depend on or integrate a focused external crate (opt-in/experimental where noted).
- **Steal**: reproduce the user- or developer-facing workflow, protocol, or test idea.
- **Skip**: conflicts with Hobel's tenets or duplicates existing Hobel capabilities without clear gain.

---

## Executive synthesis: what Hobel already beats vs real gaps

Hobel already has stronger foundations than most of these frameworks in:
- **Rendering & motion**: 128-byte uber-quad renderer (`Classic`, `Windfoil`, `Lcd`), native Apple Metal backend, dual-filter backdrop blur, native glass/Mica/Wayland blur sync, analytic springs decoupled from view code, `Live<T>`, paint reuse, damage tracking, and `hobel-ref` CPU oracle.
- **Virtualization & layout**: `hobel-taffy::LayoutStore`, measured variable-height `virtual_rows`, virtual sticky headers, `memo`, and `Tracked<T>`/`region`.
- **Platform & accessibility**: macOS/Windows/Linux/Android/iOS/Web hosts, native IME bridges (except iOS `UITextInput`), AccessKit + web DOM mirror, RTL text + mirroring, Android predictive-back progress, custom a11y actions and live regions, overlays/layer-shell/trays/menus.
- **Headless verification**: deterministic virtual clock `--snap`/`--tree`/`--script`/`--trace`/`--strip`/`--video`/`--html`, `App::playground`, `hobel dev` (`subsecond::HotFn`).

The **highest-leverage gaps** surfaced across all six frameworks cluster into **five themes**:

1. **Interactive Developer Loop** (Floem, Freya, Flutter, Zgui, Dioxus Native): Hobel has strong headless data (`--tree`, `--trace`, `--snap`) and `subsecond::HotFn`, but lacks a **connected live inspector** (tree + click-to-pick + box model + computed properties + frame timeline + idle-safe sampling), **compiler-free literal/asset reload**, and a **semantic in-process Rust test facade**.
2. **Mobile & Input Protocols** (Flutter): **Gesture arbitration** (competing nested recognizers across scroll/drag/tap/long-press/pinch/selection), **iOS `UITextInput`** (handles, loupe, floating cursor, Scribble, autofill), **process state restoration**, and an explicit **native platform-view embedding contract**.
3. **Viewport & Overlay Composition** (Flutter, Freya): A **sliver-like mixed-section virtual viewport** (composing heterogeneous virtual lists, grids, normal blocks, and collapsing/pinned headers under one scroll coordinate), **leader/follower composited overlays**, and a cohesive **docking workspace model**.
4. **Extensibility & Shaders** (Zgui, Flutter, Dioxus Native, Freya): **Checked user-authored WGSL shader effects** (build-time diagnostics, validated Rust-to-GPU uniform layout, explicit filter reach and idle-stop), **grouped backdrop blur capture**, **cross-crate asset/native-FFI metadata**, and optionally a **sandboxed Blitz HTML/CSS island** or **foreign-parent desktop/DAW plugin hosting**.
5. **App-Level Ergonomics & Large-Doc Editing** (Freya, Floem, Dioxus Native, Vizia): **Rope-backed `TextEdit`** (deltas, grouped undo, phantom-text affinity on `DisplayMap`), an optional **bounded latest-wins query cache**, **typed field projections / selector ergonomics** on plain `S`, and **typed routing/history**.

---

## Prioritized adoption matrix

### P0 — High impact, directly strengthens Hobel's core roadmap

| # | Capability | Source(s) | Action | Concrete shape for Hobel |
|---|---|---|---|---|
| 1 | **Live inspector + frame timeline** | Floem (`inspector/view.rs`, `profiler.rs`), Freya (`freya-devtools`), Flutter DevTools, Zgui (`zgui-devtools/probe.rs`) | **Steal / Adapt** | Local-only opt-in socket (never `0.0.0.0` unauthenticated). Click-to-pick element -> key, `file:line`, bounds, clip, Taffy box model, computed style, a11y node, paint-reuse status, and "why did this frame run?". Bounded frame timeline tied to existing trace data. **Idle-safe sampling** (Zgui fixed-point rule: inspector never keeps an idle app redrawing). |
| 2 | **Gesture arbitration (arena)** | Flutter (`GestureArenaManager`) | **Adapt** | Per-pointer competing recognizers along hit-test path with explicit `Pending`/`Accepted`/`Rejected`/`Cancelled` states, platform slop/timing, multi-pointer teams, unmount/focus cancellation, and trace diagnostics. Unifies conflicts between nested scroll, carousels, text selection, tap/double-tap/long-press, and pinch. |
| 3 | **iOS `UITextInput` + mobile selection polish** | Flutter (`EditableText`, `CupertinoTextMagnifier`) | **Adapt** | Complete UTF-16 geometry, marked text, candidate placement, drag handles, loupe, floating cursor, autofill, secure fields, and real-device bidi/scroll-while-dragging tests. |
| 4 | **Compiler-free literal & asset hot reload** | Dioxus Native (`dioxus-rsx-hotreload`, `manganis`) | **Steal / Adapt** | Register eligible literal/token sites with stable source IDs; diff changed source/token files against last build; push typed literal/asset updates over dev channel at frame boundary; fall back to guarded `subsecond::HotFn` or restart on structural/type changes. |
| 5 | **Semantic in-process Rust test facade** | Freya (`freya-testing::TestingRunner`, `query.rs`), Flutter (`WidgetTester`), Floem (`floem_test`) | **Steal / Adapt** | Ergonomic Rust wrapper over Hobel's runtime + virtual clock: `find::role_and_name` / key / text with uniqueness assertions, tap/drag/type/a11y-action helpers, bounded `pump_and_settle` that reports active springs/timers on timeout, and adversarial pointer-capture/focus/overlay contract tests. |

### P1 — High value for real apps and mobile/desktop parity

| # | Capability | Source(s) | Action | Concrete shape for Hobel |
|---|---|---|---|---|
| 6 | **Checked user-authored WGSL effects** | Zgui (`zgui-shader-macro`, `ShaderParams`), Flutter (`FragmentProgram`, `ImageFilter.shader`) | **Adapt** | Declarative WGSL effect layer over `hobel::compose`: build-time WGSL validation, checked Rust-to-GPU uniform layout, explicit time/filter-reach dependencies for partial damage, inherited clipping, idle-stop when hidden, and backend parity (`wgpu`, native Metal, WebGL, `hobel-ref`). |
| 7 | **Mixed-section virtual viewport (sliver protocol)** | Flutter (`RenderSliver`, `CustomScrollView`, `SliverClipRect`) | **Adapt** | Section contract returning scroll extent, visible extent, cache extent, overlap, and mounted range so `virtual_rows`, virtual grids, normal boxes, and pinned/collapsing headers compose in one scroll coordinate with stable anchoring and header-safe clipping. |
| 8 | **Rope-backed `TextEdit` + phantom-text affinity** | Floem (`editor-core`, `phantom_text.rs`), Freya (`freya-edit::RopeEditor`) | **Port (selectively) / Absorb** | Evaluate `ropey` + Floem's delta/grouped-undo/incremental-line-invalidation algorithms against Hobel's `TextEdit` (preserving marks, atomic pills, multi-caret, native IME). Extend Hobel's `DisplayMap` with phantom-text affinity for inlay hints, inline completions, and inline diagnostics. |
| 9 | **Leader/follower composited overlays** | Flutter (`CompositedTransformTarget`/`Follower`, `OverlayPortal`) | **Adapt** | Keyed leader/follower transform link evaluated at compositing/live-transform time so popovers, tooltips, and menus track scrolled anchors without relayout, keeping hit-test, clip, focus, and a11y consistent. |
| 10 | **Mobile dev transport + cross-crate asset/FFI metadata** | Dioxus Native (`dx` Android `adb reverse`, `manganis::ffi`) | **Steal / Adapt** | Extend `hobel` CLI Android/iOS dev run with device-selected reverse tunnel, authenticated/local dev session, build-ID checks, and library-declared asset/permission/Kotlin-Swift bridge metadata merged into app builds. |
| 11 | **Native platform-view contract & process restoration** | Flutter (`PlatformView`, `SurfaceProducer`, `RestorationMixin`) | **Adapt** | Separate external texture producers (camera/video/GPU) from native OS view embedding (webviews/maps) with explicit per-OS limits. Add keyed, bounded, off-frame-loop ephemeral state restoration (route, scroll anchor, focus, draft selection) for mobile process death. |
| 12 | **Shared backdrop capture (`BackdropGroup`)** | Flutter (`BackdropGroup`, `BackdropFilter.grouped`) | **Adapt** | Explicit grouping key for sibling frosted surfaces (e.g. frosted list rows) to share backdrop capture and collapse identical blur passes when clips/overlap permit; verify with GPU captures and pixel diffs. |

### P2 — Targeted / domain-dependent capabilities

| # | Capability | Source(s) | Action | Concrete shape for Hobel |
|---|---|---|---|---|
| 13 | **Cohesive docking workspace & terminal emulator** | Freya (`DockingArea`/`DockingModel`, `freya-terminal`) | **Adapt** | Build a persistable `DockingModel` (splits, tabs, edge/center/tab drop targets) atop Hobel's existing `SplitPane`/tab drag. For a first-party terminal widget, evaluate `rio-vt` + `portable-pty` mapped onto Hobel's existing terminal grid. |
| 14 | **Bounded, latest-wins async query cache + typed router** | Freya (`freya-query`, `freya-router`), Dioxus (`use_resource`, `dioxus-router`) | **Adapt / Port** | Optional typed resource/query cache over `task::spawn` + `Latest<T>`/`Attempt`: pending/stale-while-revalidate/error states, per-key dedup, entry+byte bounds, mockable test backends, no idle polling. Optional typed route/history layer over existing navigation hooks. |
| 15 | **Typed component-part theming & field projections** | Floem (`StyleClass`, `StyleProp`), Vizia 0.3 (`Lens` concept), Zgui (`zgui-ui-primitives`) | **Adapt** | Scoped, typed part-override structs in `hobel-kit` (no global CSS cascade). Prototype concise field projections over plain `S` alongside `memo`/`Tracked` only if benchmarks show ergonomic/rebuild wins. Audit overlay/focus/presence seams for reusable headless primitives. |
| 16 | **Foreign-parent desktop hosting & audio controls** | Vizia (`vizia_baseview`, `vizia-plug`, `Knob`, `normalized_map.rs`) | **Adapt / Steal** | Only if DAW/audio plugins or embedded desktop sub-windows are in scope: parented Windows/macOS/X11 host contract (keeping Hobel's stop-when-idle policy and lock-free audio-thread boundary), parameter automation gestures, rotary knob/XY-pad/meter controls, and normalized dB/Hz mappings. |
| 17 | **Optional sandboxed Blitz HTML/CSS island** | Dioxus Native (`blitz-dom`, `blitz-html`, `blitz-paint`), Freya (`freya-html`) | **Absorb (experimental)** | Only if arbitrary HTML/CSS document rendering is needed (docs, email, rich HTML). Prototype `blitz-dom`+`blitz-html`+`blitz-paint` behind an optional feature with strict local-only resource policy by default, bounded caches, and Hobel-owned viewport/a11y. Not a browser (no JS, no `<video>`, partial forms/SVG). |
| 18 | **Capability ledgers, layout/scroll test vectors, Plotters, Fluent** | Zgui (`docs/parity.md`), Freya (`torin` multi-root tests, `freya-plotters-backend`), Flutter (`BouncingScrollPhysics`/`ClampingScrollPhysics`), Vizia (`Localized`) | **Steal / Port** | Generated capability ledgers where partial specs exist; Torin multi-root invalidation & Flutter scroll-physics test vectors; optional Plotters `DrawingBackend` or Fluent i18n interop only on concrete demand. |

---

## What to Skip (and why)

| Pattern | Source(s) | Why Skip for Hobel |
|---|---|---|
| **Fine-grained signal/hook graph as primary state model** | Floem, Freya, Zgui, Dioxus, Vizia 0.4+ | Replaces plain Rust `S`, queued `&mut S` handlers, and explicit state machines with distributed handle lifetimes and effect ordering. Hobel already has `memo`, `Tracked`/`region`, and `Live<T>`. |
| **Global CSS cascade / Stylo / RSX view macros** | Dioxus Native, Zgui, Vizia | Violates Hobel's "plain Rust functions returning `El`, no view macros" tenet, adds heavy build/runtime complexity, and creates a second styling/invalidation language. |
| **Replacing Taffy with Morphorm or Torin** | Vizia, Freya | Hobel already owns `hobel-taffy::LayoutStore` with Flexbox/Grid/Block and caching; no benchmark shows Morphorm or Torin wins overall. Steal only ergonomics and adversarial test cases. |
| **Replacing Hobel's uber-quad renderer with `anyrender` / `floem_renderer` / Skia** | Dioxus Native, Floem, Freya, Vizia | Lowest-common-denominator traits obscure batching, native Metal, Windfoil/Slug/Lcd text, backdrop sync, and `hobel-ref` parity. Keep Hobel's renderer; finish planned `vello_gpu` sparse strips for complex vectors. |
| **Widget / RenderObject class hierarchy & Dart-style VM hot reload** | Flutter | Incompatible with Hobel's flat retained arenas and Rust ABI; steal workflows and protocols instead. |
| **Unsecured devtools sockets & continuous baseview polling** | Freya (`0.0.0.0:7354`), Dioxus (`dioxus-devtools`), Vizia (`baseview`) | Violates security and zero-idle-work invariants. |
| **Bare DRM/console backend** | Zgui (`zgui-console`) | Experimental, unpublished, heavy seat/device ownership commitment with no current Hobel product need. |

---

## Sources accessed (2026-12-10)

- **Dioxus Native**: https://crates.io/crates/dioxus-native, https://github.com/DioxusLabs/dioxus/releases/tag/v0.8.0-alpha.4, https://github.com/DioxusLabs/blitz/tree/v0.3.0-beta.6, https://blitz.is/status/elements, https://blitz.is/status/css, https://blitz.is/roadmap, https://github.com/DioxusLabs/anyrender, https://docs.rs/crate/manganis/0.8.0-alpha.4
- **Freya**: https://crates.io/crates/freya, https://github.com/freya-rs/freya/tree/v0.6.0-alpha.4, https://freyaui.dev/posts/0.4/, https://freyaui.dev/posts/0.5/
- **Floem**: https://crates.io/crates/floem, https://github.com/lapce/floem/commit/26f8544e0b962556709531295f6395d8017b541e
- **Vizia**: https://crates.io/crates/vizia, https://github.com/vizia/vizia/commit/dd5182a886a6e0f9d36561bccd319fe4f5e986a5, https://github.com/vizia/vizia/releases/tag/0.4.0, https://github.com/vizia/vizia/tree/0.3.0, https://github.com/vizia/morphorm, https://github.com/vizia/vizia-plug
- **Zgui**: https://crates.io/crates/zgui, https://github.com/zortax/zgui/commit/e5ee44fb3c2bdeaf78364330ff24e8ed62677a18
- **Flutter**: https://flutter.dev/blog/whats-new-in-flutter-3-50, https://flutter.dev/blog/whats-new-in-flutter-3-47, https://docs.flutter.dev/resources/architectural-overview, https://docs.flutter.dev/perf/impeller, https://docs.flutter.dev/tools/devtools/inspector, https://docs.flutter.dev/tools/widget-previewer, https://api.flutter.dev/flutter/rendering/SliverConstraints-class.html, https://api.flutter.dev/flutter/gestures/GestureArenaManager-class.html

## Recommendation

Use this report to seed concrete specs/plans in order:
1. **Live inspector + semantic Rust test facade** (fast payoff across every future feature).
2. **Gesture arbitration + iOS `UITextInput`** (unblocks mobile feel and parity).
3. **Compiler-free literal/asset hot reload** (closes the biggest iteration-speed gap).
4. **Checked WGSL effects + mixed-section virtual viewport + rope `TextEdit`** (next core capability wave).
5. Decide explicitly whether **DAW/foreign-parent desktop hosting** or a **sandboxed Blitz HTML island** are in Hobel's product scope before investing in them.
