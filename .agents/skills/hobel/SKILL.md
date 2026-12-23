---
name: "hobel"
description: "Build, style, optimize, and verify cross-platform Rust UI applications with Hobel, hobel-kit, and hobel-cli across desktop (macOS, Windows, Linux), mobile (Android, iOS, Wear OS), and WebAssembly. Use whenever scaffolding a Hobel app, editing Hobel.toml or [patch.crates-io] pins, configuring dependency assets or debug reload, resolving gesture conflicts, building mixed virtual viewports and anchored overlays, writing plain-Rust views with El/Tx/Cx, Taffy layout, hobel-kit components, springs, accessibility, or verifying UI headlessly with hobel screenshot, TestApp, and hobel audit. Deep dives live in sibling skills hobel-mobile, hobel-fluent, hobel-islands, hobel-graphics, hobel-preview, and hobel-performance."
license: "MIT"
compatibility: "OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, GitHub Copilot"
metadata:
  version: "1.1.0"
  created: "2026-12-13T20:48:00+01:00"
  updated: "2026-12-13T20:48:00+01:00"
  verified: "2026-12-13"
  owner: "hobel"
  delete-when: "Hobel ships built-in compiler/LSP guidance that supersedes this skill."
  keywords: "hobel,virtual-sections,gesture-arbitration,anchor-follower,dev-reload,hobel-kit,hobel-cli,rust,ui,gui,wgpu,taffy,parley,accesskit,springs,cross-platform,desktop,android,ios,wasm,webgpu"
---

# Building Applications with Hobel

Hobel is a native GPU-rendered Rust UI framework (Taffy layout, Parley text, AccessKit accessibility, analytic springs, wgpu + native Apple Metal) for macOS, Windows, Linux, Android, iOS, and WebAssembly. Views are plain Rust functions returning `El` — no view macros, no hidden reactive signal graphs.

This skill sits on top of the `rust` skill and pairs with `ui-ux-design`, `ui-ux-implementation`, and `ui-ux-testing` when available. It teaches **building apps with Hobel**; framework-contributor rules live in the Hobel repository's `AGENTS.md`.

- **Installing Hobel CLI & skills:** install `hobel` / `cargo-hobel` once with `cargo install --git https://github.com/furbyhaxx/hobel --branch dev hobel-cli` (or `--rev <dev-rev>` / `--path <checkout>/crates/hobel-cli`, or `cargo binstall hobel-cli`). Install the matching skills into a project with `hobel skill install --claude-symlink` (or `hobel create my-app --with-skill`), or user-wide with `hobel skill install --global`.

## Workflow

1. **Install CLI if missing, then inspect or scaffold.** Check `command -v hobel`; if absent, install `hobel-cli` from git (`cargo install --git https://github.com/furbyhaxx/hobel --branch dev hobel-cli`) or a local checkout (`cargo install --path crates/hobel-cli`). For a new app, scaffold with `hobel create <path> --platforms desktop,android,web` (add `--with-skill` to copy the Hobel skills into the new repo). For an existing app, check `Hobel.toml`, `[patch.crates-io]` pin alignment (`hobel check --pins-only`), and existing theme/shell patterns before editing.
2. **Model plain state `S` and explicit state machines.** Keep app state in one plain Rust struct `S`. Model modal or timed behavior (drags, retries, delays, sheets) as `hobel::machine` (`enum State` + `fn step(&mut State, Event) -> Effects<Effect>` fenced by `Attempt`). Move slow or blocking work off the UI thread with `App::on_ready`, `hobel::task::spawn`, `hobel::task::serve`, and `hobel::Latest<T>`.
3. **Choose the design system and shell for the target.**
   - Custom-branded or cross-platform apps: use `hobel-kit` (`Kit::for_cx`, `Kit::from_palette`, `Kit::neutral`).
   - Windows / Fluent 2 desktop apps: load `hobel-fluent`.
   - JetBrains Islands desktop/web/mobile workbenches: load `hobel-islands`.
   - Deep Android/iOS/Wear OS apps: load `hobel-mobile`.
   - Custom GPU effects, shaders, lighting, canvas, or live video/camera: load `hobel-graphics`.
   - Zero-recompile live TSX/JSX GPU UI previews, visual choice rounds, or custom preview players: load `hobel-preview`.
4. **Build responsive, accessible, 120 Hz UI.** Use explicit `.key(..)` strings, `Cx::layout_size` for dimensions, `Live<T>` + `Tx::live_only()` for continuous motion, `El::virtual_rows` / `hobel::memo` for large lists, `hobel_kit::root(body, overlays)` for popovers/dialogs/menus/toasts, semantic `role`/`label` on custom controls, and respect `Cx::system_dark()`, `Cx::is_reduced_motion()`, `Cx::system_text_scale()`, and `Cx::safe_area()`.
5. **Run the verification gate before calling work done.** Run `hobel check --pins-only`, `hobel audit --strict`, `hobel test --headless`, and render + inspect headless PNG/tree output (`hobel screenshot -o preview.png --tree`). For a measured jank, cold-start, or memory pass, load `hobel-performance`.

### Choose the relevant workflow

- For a feed mixing grids, variable-height rows and pinned headers, use `El::virtual_sections` and `ScrollSection`. Keep row keys stable across sections. For controls that follow a scrolling row, mount an `anchor_follower` outside the clip. See [core architecture](references/core-architecture.md) for placement, nested scrolling and gesture arbitration.
- For an embedded canvas, attach typed markers via `El::data` and use `Runtime::pick_local::<Marker>(key, [x, y])` or `Tx::pick_local::<Marker, State>(key, [x, y], callback)` to get the nearest marked ancestor in local coordinates. For TSX use `PreviewSurface::pick` or `pick_in` (see `hobel-preview`).
- For Rust debug edits, use `[run]` in `Hobel.toml` and register one callback on ready. See [setup and CLI](references/setup-and-cli.md) for theme tokens, assets, `dev_literal!`, inspector traces and Cargo dependency packaging. Use `hobel-mobile` for the device launch steps.

### Read on demand

| Task | Read |
| --- | --- |
| Project setup, `Hobel.toml`, `[patch.crates-io]` pins, `hobel` CLI | [references/setup-and-cli.md](./references/setup-and-cli.md) |
| State `S`, `El`, Taffy layout rules, `Tx`/`Cx`, `Live<T>`, `memo`, `virtual_rows`, `machine`, `Latest`, persistence | [references/core-architecture.md](./references/core-architecture.md) |
| UI/UX craft, `Kit` theming, `hobel-kit` component selection, springs & `Scene` transitions, accessibility, i18n/RTL | [references/ui-ux-craft.md](./references/ui-ux-craft.md) |
| Desktop shells (`SplitView`, `Sidebar`, `Titlebar`, multi-window, menus, trays, shortcuts, `SystemMaterial`, overlays) | [references/platform-desktop.md](./references/platform-desktop.md) |
| WebAssembly (`wasm32`, `CpuFirst`, `web-build.sh`, `dev_state`, DOM a11y, browser limits) | [references/platform-web.md](./references/platform-web.md) |
| Headless `--snap`/`--tree`/`--script`/`--trace`/`--strip`, `TestApp`, `hobel inspect`, `hobel audit`, `--mobile` preview | [references/verification.md](./references/verification.md) |
| Android, iOS, and Wear OS UX, insets, predictive back, SAF/camera/audio/alarms/widgets, APK/AAB/IPA packaging | skill `hobel-mobile` |
| Fluent 2 desktop apps (`hobel-fluent`, `FluentTheme`, `FluentScope`, `TitleBar`, `NavigationView`, `DataGrid`, Mica) | skill `hobel-fluent` |
| Islands desktop/web/mobile workbenches (`hobel-islands`, `IslandsTheme`, `IslandsScope`, `ToolStripe`, `EditorTabs`, `QuestionnaireDock`) | skill `hobel-islands` |
| Custom GPU passes (`Compositor`), `hobel-fx`, `hobel-light`, WGSL `El::shader`, vector `Shape`/`canvas`, media | skill `hobel-graphics` |
| Live TSX/JSX GPU UI previews, clickable design rounds, custom TSX/Rust widgets (`hobel preview`, `crates/hobel-preview`, `answers.jsonl`) | skill `hobel-preview` |
| Profiling, `--profile perf` paired medians, `hobel audit`, `scripts/motion-audit`, cold-start & idle optimization | skill `hobel-performance` |

## Minimal runnable starter

```rust,hobel-skill-check
use hobel::{App, AppSpec, Cx, El, col, text};
use hobel::tok::motion;
use hobel_kit::{Button, ButtonVariant, Kit, Switch, root};

#[derive(Default)]
pub struct State {
    enabled: bool,
    count: u32,
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    let overlays = Vec::new();
    let body = col()
        .w_full()
        .h_full()
        .center()
        .gap(16.0)
        .padding(24.0)
        .fill(k.c.bg_base)
        .child(
            text(format!("Clicks: {}", s.count))
                .key("counter")
                .font(k.ty.ui_medium)
                .color(k.c.text_strong),
        )
        .child(
            Switch::new(s.enabled)
                .label("Sync")
                .on_toggle(|s: &mut State| s.enabled = !s.enabled)
                .build(&k),
        )
        .child(
            Button::new("Increment")
                .variant(ButtonVariant::Contrast)
                .on_press(|s: &mut State| s.count += 1)
                .build(&k)
                .motion(motion::SNAPPY),
        );
    root(body, overlays)
}

pub fn build_app() -> App<State> {
    App::new(AppSpec::new("Counter", (360.0, 260.0), State::default, view))
        .on_ready(|_| {
            // Start network, indexing, or background services here — after frame 1.
        })
}
```

## Efficient-by-construction invariants

Apply these from the first line (and verify with `hobel audit --strict`):

- **Fast frame 1:** start slow work (network, disk indexing, status polls) from `App::on_ready`, after the first frame. Land data that arrives immediately after launch with `tx.instant()` so startup does not visibly pop or bounce.
- **Zero work at rest:** `poll` returns `true` only when visible state changed; stop repeating timers and custom `Compositor::animating` loops once settled. An idle window submits zero GPU frames.
- **Never rebuild views to animate or scroll:** views declare target styles on commits; `Spring` tracks, `Live<T>`, and scroll physics advance between commits without calling `view`. Read sizes with `Cx::layout_size` or `Cx::layout_with` (never full `.layout()` rects or `.window_layout()`) so scroll does not trigger view rebuilds, and call `tx.live_only()` in handlers that only mutate `Live<T>`.
- **Mount only visible rows:** use `El::virtual_rows` (building row content inside its closure, never pre-building a `Vec<El>` and passing it to `.virtualize`) and `hobel::memo` for rows or panes that rarely change.
- **Zero file I/O in the frame loop:** never read, stat, write, sync, or rename files on the UI thread during frames, input, or animation. Run persistence off-thread via `hobel::task::spawn`, and keep persistence APIs free of `std::fs`/`PathBuf` in code shared with `wasm32`.
- **Bound every cache:** bound in-memory caches in both entries and decoded pixel bytes (never encoded file size).

## High-signal gotchas

1. **Cargo ignores `[patch.crates-io]` inside dependencies.** Every workspace depending on Hobel must repeat all 10 patched crates at the exact same git URL and `rev` in its root `Cargo.toml` (`references/setup-and-cli.md`), then confirm with `hobel check --pins-only`.
2. **`Hobel.toml` has a capital `H` and strict keys.** Unknown keys and lowercase `hobel.toml` fail with an error.
3. **Scroll views inside flex columns collapse to `0 pt` unless bounded.** `.grow(1.0)` sets `flex-basis: 0`; give an ancestor `.h(..)` or `.h_full()` and put `.min_h(0.0)` on every intermediate flex column above `.scroll(..)`.
4. **Mount overlays at the root.** `hobel-kit` overlays (`Dialog`, `Popover`, `Menu`, `Select`, `Combobox`, `Tooltip`, `HoverCard`, `ToastRegion`) take `&mut layer` and must be mounted via `hobel_kit::root(body, layer)` (or `BottomSheet::mount`) so they escape ancestor clips and sort above siblings.
5. **Do not add safe area and keyboard inset together.** Use `bottom = safe_area[2].max(cx.keyboard_inset())` on mobile; Hobel already pads fixed-height content above the soft keyboard unless the view reads `cx.keyboard_inset()`.
6. **Return immediately from `hobel::android_main!`.** `App::run` / `try_run` only register the app on Android and return immediately; never block, start another loop, or call `std::process::exit`.
7. **Do not assume struct-literal stability on builder-extended types.** Prefer constructors and builder methods on `AppSpec`, `Env`, `Elevation`, `PaletteSeed`, `OverlaySpec`, `TextStyle`, `RunOptions`, `ScrollSpec`, `Span`, `ByteFrame`, `SurfaceDraw`, and `LayerSpec`.
8. **Scope element keys.** Use stable, unique `.key(..)` values (`"sidebar/item-42"`) on animated, stateful, or list elements so springs retarget cleanly and never collide with internal component keys.
9. **Keep flex/markdown nesting shallow on mobile and web.** `wasm32`, iOS, and Android run without Taffy stack continuation.
10. **Icon-only controls need `.label(..)`.** Screen readers and `TestApp::a11y_issues` flag unnamed interactive controls; use `Kit::for_cx` so touch targets automatically scale to >=44 pt on touch devices, and give a control that must stay drawn small its 44 pt with `El::hit_outset`.

## Required verification gate

Before reporting a Hobel app or UI change done:

1. **Pins & config:** `hobel check --pins-only` (or `hobel check --audit`).
2. **Static perf audit:** `hobel audit --strict` — fix every finding (blocking UI-thread I/O, whole-rect layout reads, missing `live_only`, unbounded static maps, pre-built virtual rows).
3. **Tests with strict paint-reuse check:** `hobel test --headless` (runs with `HOBEL_PAINT_KEEP_STRICT=1` and `HOBEL_ALLOW_NO_GPU=1`), plus `TestApp` interaction and `a11y_issues` assertions.
4. **Visual & semantic proof:** render representative states and viewports headlessly and **inspect the PNG images** plus element tree:
   ```sh
   hobel screenshot -o preview.png --tree
   # Or directly on a debug/tooling binary:
   cargo run -- --snap light.png --theme light --size 1280x800 --settle
   cargo run -- --snap mobile.png --mobile phone --theme dark --settle
   ```
5. **Interactive check when live surfaces matter:** `hobel run` (desktop hot-patch), `hobel run --mobile phone` (desktop mobile preview with `F8` virtual keyboard), `hobel run -d web --open`, or `hobel run -d android`.
