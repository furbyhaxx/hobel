# hobel

Hobel's core crate: views, layout, animation, GPU rendering, text, native platform bridges, and
headless agent tooling. Apps depend on `hobel` alone; it re-exports the public APIs of the
foundation crates beneath it (`hobel-core`, `hobel-motion`, `hobel-gpu`, `hobel-image`, `hobel-text`,
`hobel-edit`, `hobel-spell`, `hobel-media`).

- **How it works internally:** [`ARCHITECTURE.md`](../../ARCHITECTURE.md) (crate layering,
  single-thread frame pipeline, `RuntimeCore` state ownership, hosts, and shader variants).
- **Runnable apps and scenes:** [`examples/README.md`](../../examples/README.md) (`settings`,
  `hello`, `kit-gallery`, `overlay`, `video-tiles`, `live-values`, `shapes`, `web-hello`).
- **Companion docs:** [`hobel-kit`](../hobel-kit/README.md) (themable components),
  [`hobel-cli`](../hobel-cli/README.md) (`hobel create`, `hobel run`, `hobel check`),
  [`WEB.md`](../../WEB.md), and [`ANDROID.md`](../../ANDROID.md).

![dark](../../demo/settings-dark.png)

## Depending on Hobel

Pin Hobel to a `dev` revision. Cargo does not inherit `[patch.crates-io]` from a git dependency, so
copy every patch listed in Hobel's [root `Cargo.toml`](../../Cargo.toml) into your workspace root
`Cargo.toml` at the exact same `rev`:

```toml
[dependencies]
hobel = { git = "https://github.com/furbyhaxx/hobel", rev = "<rev>" }

[patch.crates-io]
winit = { git = "https://github.com/furbyhaxx/hobel", rev = "<rev>" }
sctk-adwaita = { git = "https://github.com/furbyhaxx/hobel", rev = "<rev>" }
parley_engine = { git = "https://github.com/furbyhaxx/hobel", rev = "<rev>" }
wgpu-hal = { git = "https://github.com/furbyhaxx/hobel", rev = "<rev>" }
naga = { git = "https://github.com/furbyhaxx/hobel", rev = "<rev>" }
accesskit_windows = { git = "https://github.com/furbyhaxx/hobel", rev = "<rev>" }
accesskit_macos = { git = "https://github.com/furbyhaxx/hobel", rev = "<rev>" }
accesskit_atspi_common = { git = "https://github.com/furbyhaxx/hobel", rev = "<rev>" }
accesskit_unix = { git = "https://github.com/furbyhaxx/hobel", rev = "<rev>" }
accesskit_android = { git = "https://github.com/furbyhaxx/hobel", rev = "<rev>" }
```

Patch `winit` and `sctk-adwaita` together (Hobel's `winit` calls
`AdwaitaFrame::content_corner_radius`), and patch `accesskit_atspi_common` and `accesskit_unix`
together on Linux so AT-SPI advertises and serves `TableCell`.

### From a mirror or without network

Cargo treats every distinct `(git URL, rev)` pair as a separate source. Every Hobel dependency and
`[patch.crates-io]` entry must share one URL and one `rev`, or Cargo either builds two copies of
Hobel or skips patches with ``Patch \`...\` was not used in the crate graph``.

1. **Git URL rewrite (recommended):** keep `https://github.com/furbyhaxx/hobel` in `Cargo.toml`,
   set `[net] git-fetch-with-cli = true` in `.cargo/config.toml`, and configure
   `git config --global url."<mirror>".insteadOf "https://github.com/furbyhaxx/hobel"` on
   restricted runners. `Cargo.lock` stays identical across machines.
2. **Mirror URL in manifests:** rewrite every Hobel dependency and patch line together;
   `Cargo.lock` records the mirror URL.
3. **Vendoring:** run `cargo vendor` where the source is reachable and commit the generated
   `[source]` config for offline builds.

For offline CI without vendoring, warm a stable `CARGO_HOME` path once with `cargo fetch` and
build with `--offline` or `--frozen`.

### Bumping Hobel

1. Read `git show <rev>:Cargo.toml` and align `rev` and the `[patch.crates-io]` crate list across
   your workspace.
2. Run `cargo check` and verify zero `Patch ... was not used` warnings.
3. On web targets, match `wasm-bindgen-cli` to the locked `wasm-bindgen` version (see
   [`WEB.md`](../../WEB.md)).
4. Verify in CI with [`scripts/check_hobel_pins.py`](../../scripts/check_hobel_pins.py):

```sh
git -C path/to/hobel show <rev>:Cargo.toml > hobel-Cargo.toml
python3 check_hobel_pins.py --hobel-manifest hobel-Cargo.toml
```

### Linux system packages

Linux builds link `libxkbcommon` and `libwayland-client`:

- **Debian/Ubuntu:** `apt-get install libxkbcommon-dev libwayland-dev` (plus `libxkbcommon-x11-0`
  and `mesa-vulkan-drivers` for X11/Xvfb or software Vulkan).
- **Fedora:** `dnf install libxkbcommon-devel wayland-devel`
- **Arch:** `pacman -S libxkbcommon wayland`

Headless `--snap` runs need no display server. Visible opaque and transparent windows fall back to
`CpuPainter` when no Vulkan driver is present unless `CpuFirst::Off` or `WGPU_ADAPTER_NAME` is set.
Wayland-only apps can disable the default `x11` feature (`default-features = false`) so no X11
libraries are linked (clipboard then uses `wl-clipboard-rs` over Wayland data-control).

## Core model

### Views, state, and background work

- **Plain Rust views:** `fn view(s: &S, cx: &mut Cx<S>) -> El` builds an element tree with
  `row()`, `col()`, `el()`, and `text()`. Explicit `.key(..)` strings preserve retained identity
  across commits; scope app keys (or use `"parent/child"` paths) so they don't collide with
  component internals.
- **Queued handlers:** `.on_press(|s: &mut S| ..)`, `.on_press_tx(|s, tx| ..)`, and
  `.on_drag(|s, drag, tx| ..)` queue mutations between frames with `&mut S`, then re-run `view`
  and retarget spring tracks. Pointer hover and press states retarget tracks directly without
  re-running `view`.
- **High-frequency values (`Live<T>`):** scroll offsets, zoom, audio meters, and canvas pan/scale
  bind directly through `Live<f32>` (`El::live_opacity`, `El::live_translate`, `El::live_scale`)
  and `Tx::live_only()` with zero view commits per frame (see `examples/live-values`). Scaling
  does not clip to the element's box; clip an unscaled parent viewport (`.clip_soft(0.0)` or
  `.clip_rounded(r)`).
- **Off-thread work:** `hobel::Latest<T>` runs debounced latest-wins queries on a bounded worker
  pool and wakes `poll` once with the newest answer; `hobel::task::spawn` and `hobel::task::serve`
  run one-off tasks and long-lived services off the UI thread; `hobel::machine` models modal/timed
  flows as pure `step(&mut State, Event) -> Effects<Effect>` state machines fenced by `Attempt`.
- **Large lists and caching:** `El::virtual_rows` mounts only visible rows plus overscan (skipping
  `view` during pure scroll remounts when `&S` is unchanged), and `hobel::memo` shares unchanged
  subtrees, flattened nodes, and Taffy layout subtrees across commits.
  Use `El::virtual_sections` on the same growth stack for a mix of lazy
  `ScrollSection::block` banners, `ScrollSection::sticky_header` titles,
  `ScrollSection::grid` tiles and `ScrollSection::rows` runs.
  They share one height estimate and overscan window. Row builders receive
  section-local indices. Keep keys unique across the stack. For a grid
  named `photos` with three columns, reveal cell 8 by scrolling to
  `photos:row:2`. Only mounted rows build their cells, including the last
  partial row. Give cells an item role such as `listitem` for grid-wide
  accessible positions and totals. A mixed sticky header clips the rows below
  its visible edge. Use `ScrollSection::collapsing_header(key, min_height, build)`
  to pin the bottom strip of a measured header, or `floating_header` to
  reveal more of it immediately on reverse scroll. List item positions span
  row runs and exclude blocks, headers and packed grid rows. Set
  `virtual_row_set_pos` when row runs include non-items such as dividers.
  To inspect geometry after a frame, call `Runtime::section_geometry` with
  the stack key and zero-based section index. Empty sections keep their
  index. Grid ranges count packed rows. Unmounted items use estimates.
- **Collapsing pages with a nested list** can opt in with
  `col().h(400.0).scroll(ScrollSpec::default()).coordinated_scroll()` on the
  inner list. The nearest vertical scroll parent moves first on the way down,
  then the list consumes any remaining distance. Scrolling back reverses the
  order. The pair clamps at its ends and takes wheel notches directly.

### Layout rules

Hobel uses Taffy 0.15 (Flexbox and CSS Grid) over `hobel-taffy::LayoutStore`. Every element defaults
to `display: flex`, `position: relative`, `flex-shrink: 0`, and `box-sizing: border-box` (`col()`
is `column`; `row()`, `el()`, and `text()` are `row`). Borders paint inside the box with zero
layout width unless `.border_layout()` is set.

- **Scrolling inside flex columns:** `.grow(g)` sets `flex: g 1 0` (`flex-basis: 0`), so a grown
  `.scroll(..)` inside an unbounded auto-height ancestor collapses to `0 pt`. Bound an ancestor's
  height (`.h(..)` or `.h_full()`) and add `.min_h(0.0)` on every intermediate flex column above
  the scroll viewport.
- **Truncation:** `.shrink()`, `.truncate()`, `.truncate_middle()`, `.truncate_head()`, and
  `.truncate_fade()` set `flex-shrink: 1` and lower automatic `min-width` to `0`.
- **Overlays and sticky headers:** `.anchored*` positions popovers and menus against an anchor
  key, flipping and clamping inside the window (or `.anchored_in(key)` boundary; `.anchored_fit`
  clamps both axes so long menus scroll). `.sticky_top`, `.sticky_bottom`, and `.sticky_left` pin
  headers during paint and hit testing without re-running layout.
  Give a row `.anchor_target("row")` or use its existing key. Mount the overlay later outside
  the scroll clip with `.anchor_follower("row", AnchorSpec::new(Side::Bottom, Align::Start, 4.0).fit(true))`.
  It follows the painted row, hiding when fully clipped or unmounted. Set
  `.hide_when_clipped(false)` on the spec to keep a mounted row's overlay at the edge.

### Touch gesture priority

Use `.touch_gesture_priority(1)` on a scroll viewport to let it pan over a draggable row on the same axis. A row with `.touch_gesture_priority(2)` can keep that drag. Priority is an `i8` and defaults to zero. The arena compares eligible candidates when the contact passes its movement threshold. A direct drag wins a tie with the viewport. For pressable children, the innermost tied `.claims_drag_axis(...)` ancestor or viewport wins. Ancestor claims still leave direct drags alone. Check `Drag::cancelled()` on `Phase::Up` before committing a value. Mouse input, immediate drags, selection and multi-touch keep their existing rules.

For a canvas that pans in a child and zooms in a parent, give both handlers `.touch_gesture_team(7)`. The innermost two-finger handler at the initial midpoint selects the team for that contact pair. Only matching ancestors may receive the other channels or accept a declined channel. Leave the innermost handler untagged for ordinary bubbling. Trackpad events keep their existing routing.

Windows `WM_POINTER` pen contacts report a `TouchTool::Stylus` sample and normalized pressure when available. Winit supplies no tilt, orientation or eraser distinction for these contacts.

On the web, canvas pen events retain mouse routing and attach the current browser pressure, tilt, orientation and tool identity. Coalesced positions share the enclosing event sample.

### Motion, rendering, and materials

- **Analytic springs:** `Spring::new(duration, bounce)` tracks retarget keeping exact position and
  velocity. Layout animates per edge so stationary edges never jiggle; `Transition` keeps removed
  keyed elements mounted until their exit settles; colours interpolate in premultiplied OKLab.
  Nothing animates on frame 1; `Tx::instant()` snaps state updates; Reduce Motion replaces spatial
  travel with `REDUCED_FADE`.
- **Renderer and blending:** one instanced 128-byte uber-quad pipeline (`Classic`, `Windfoil`, and
  subpixel `Lcd` variants) draws rounded/squircle rects, borders, analytic Gaussian outer/inset
  shadows (`blur = 2σ`), Oklab linear/radial gradients, vector paths (`Shape`, `Area`), images,
  and glyphs, with inline soft-edge clips on every instance. All hosts and `Offscreen::new` blend
  in sRGB by default; `.srgb_blend(false)` (with `OFFSCREEN_FORMAT_LINEAR`) opts into linear-light
  blending.
- **Effects and backdrops:** `El::backdrop_blur` blurs in-window content behind an element;
  `El::system_material` (`Glass`, `Popover`, `Sidebar`) composes native `NSGlassEffectView` /
  `NSVisualEffectView` underlays on macOS (synced via `presentsWithTransaction`), Mica/Acrylic on
  Windows 11 (`windows-system-material`), and Wayland blur on Linux (drop opaque fills or use
  translucent alpha so the blur shows through); `WindowBackdrop` configures whole-window OS
  materials. Apps needing custom GPU passes (`hobel-fx`, `hobel-light`, `examples/gpu-compute`)
  attach a `Compositor<S>`.

### Text, editing, and key routing

Parley shapes and wraps text (two-tier shape + line-break cache so width resizes re-break without
reshaping). Default `FontSmoothing` is `On` (CoreGraphics pipeline port with ppem-dependent
subpixel steps and dilation) on macOS and Mac browsers, and `WindfoilChromium` (GPU outline box
coverage with Skia text gamma) elsewhere; `Off`, `DirectWrite`, `Windfoil`, `Slug`, `HintedGpu`,
`Hinted`, `WindfoilRgb`, and `ClearType` are selectable via `App::font_smoothing` or
`Tx::set_font_smoothing`.

`TextEdit` (`crates/hobel-edit`) provides single-line, multi-line, and rich text editing (inline
`Mark`s, `Mark::Pill` chips, paragraph blocks, multi-caret, bounded undo, HTML clipboard
import/export), paired with native IME bridges on macOS (`NSTextInputClient`), Windows (IMM32
clauses and reconversion), Wayland (`zwp_text_input_v3`), Android (`InputConnection`), and web
(sliding-window `<textarea>`), plus platform spellchecking (`hobel-spell`), cross-block
`selectable(true)` text, and `positioned_text(&PositionedText)` for glyph-less selectable and
accessible text layers over externally rendered pages (such as PDF bitmaps).

### Key routing

OS keys (after global shortcuts and native menu key equivalents) route to the first step that
consumes them:

1. **Active IME preedit:** `Return` and `Escape` during composition stay inside the input method.
2. **`App::on_key_capture`:** window-wide capture hook (skipped during IME composition);
   `tx.text_focused()` reports editor focus, `tx.key_inferred()` marks modifier releases
   inferred from state changes or focus loss (`App::modifier_keys`), and `tx.key_from_back()`
   marks an `Escape` that is Android's Back.
3. **Active `El::key_layer` / `El::key_layer_up`:** routes keys to the topmost non-exiting,
   input-reachable key layer (not behind an open modal or `inert`) before focused routing when
   focus is outside the layer, or at the layer boundary when focus is inside.
4. **`El::on_key_preview`:** outermost-first capture walk from allowed ancestors down to the
   focused element (including focused text fields; stops at modal/`modal_scope`/inert boundaries).
5. **`El::on_key` / `El::on_key_any`:** innermost-first bubble walk from the focused element
   (skipped when a text field has focus).
6. **Default button:** unmodified `Return` presses `default_button()` unless the focused element
   claims `Return` (a field with `on_submit`, a `press_on_return()` control, a list/menu/tree/grid
   row, or a link).
7. **Field `on_input_key` & popovers:** runs on the focused editor; then unmodified `Escape`
   closes the topmost `El::on_escape` surface not behind a modal.
8. **Unfocused `App::on_key`:** runs when `tx.focused()` is `None`.
9. **Built-in focus navigation:** `Escape` dismisses the active modal (whole-window or
   `.modal_scope(host)`); `Tab`/`Shift+Tab` (and opt-in `Option+Tab`) move focus; arrows/Home/End/Page
   keys drive sliders and `focus_group`s; `Space` activates controls; `Return` activates
   `press_on_return()` items, rows, and links.
10. **Focused `TextEdit` editor:** handles typing, caret motion, selection, and clipboard shortcuts.
11. **Focused `App::on_key`:** fallback with `tx.focused()` set for keys the focused control
    passed up.
12. **Selectable text copy:** `Cmd/Ctrl+A` and `Cmd/Ctrl+C` on active read-only selections.
13. **Viewport paging:** `PageUp`, `PageDown`, `Home`, and `End` scroll the nearest overflowing
    scroll viewport around focus, the pointer, or the tree.

### Windows, trays, overlays, and media

- **Multi-window & lifetime:** `App::window`, `hobel::open_window`, and `hobel::run_windows` run
  multiple independent typed windows in one process, while `App::shared_window`,
  `Tx::open_shared_window`, and `AppHandle::open_shared_window` (`SharedWindowSpec<S>`) open
  secondary windows over the primary app's shared state `S` with automatic cross-window dirty/wake
  sync; `App::keep_running` / `windowless` keep tray or background apps alive after windows
  close; `App::single_instance` focuses an existing instance; `App::on_open_url` and
  `App::on_open_files` handle deep links and document opens.
- **Menus, trays, dialogs, and OS integration:** native menu bars (`App::menu`), pop-up/context
  menus (`Tx::popup_menu`), system status/tray items (`App::tray`: macOS `NSStatusItem`, Windows
  notification icons, Linux StatusNotifierItem), global shortcuts (`App::shortcuts`), native file
  dialogs (`native-file-dialog`) and modal alerts (`MessageDialog`), OS file drops (`on_drop_files`, `on_file_drag` across macOS,
  Windows, Wayland, and X11) and outbound drags (`drag_out` across macOS, Windows, Wayland, and
  X11 XDND v5), launch-at-login (`hobel::login_item`), Spotlight indexing (`hobel::spotlight`),
  credential storage (`hobel::credentials`), haptics (`Tx::haptic`), and `hobel-notify`
  notifications.
- **Overlays & embedded hosts:** `App::overlay` creates non-activating always-on-top surfaces
  (macOS `NSPanel`, Wayland `wlr-layer-shell`, X11 override-redirect, Windows `WS_EX_NOACTIVATE`
  tool windows; see `examples/overlay`). `LayerHost<S>` (`platform::embed`) renders directly into
  an Apple `CAMetalLayer` on macOS and iOS.
- **Images, video, and audio:** `Pixels` updates dynamic RGBA buffers without re-running `view`;
  `NativeSurface` imports zero-copy GPU video frames (macOS `IOSurface` via `CVMetalTextureCache`,
  Windows D3D shared textures, Linux dmabufs; see `examples/video-tiles`); `hobel-media` provides
  `Player`, `Thumbnails`, `Recorder`, and `AudioOutput`.
- **Web pages:** `web_frame(url)` / `El::web_frame(WebFrame)` shows a page in a sandboxed
  `<iframe>` (default `WebFrameSandbox::STRICT`: scripts and forms only) that follows its element
  through scrolling, resizing and zoom, is cut by its scroll views, hides while an app overlay lies
  above it, and goes when the element unmounts. Web only: on native `web_frame_supported()` is
  `false` and the element draws its placeholder (see `examples/web-frame`, `WEB.md`).

## Accessibility

Every window and overlay exposes its tree through [AccessKit](https://accesskit.dev) (macOS
`NSAccessibility` / VoiceOver, Windows UI Automation / Narrator & NVDA, Linux AT-SPI / Orca) via
the default `accessibility` feature (`crates/hobel/src/a11y/`), and browser builds maintain a
semantic DOM mirror (`WEB.md`).

- **Lazy and incremental:** nothing builds until an assistive client queries the surface;
  subsequent frames diff and send only changed nodes.
- **Semantic defaults:** `El::role`, `El::label` (or inner text on buttons/rows/tabs), `.key(..)`
  as the automation ID, focus, `expanded`, `checked`, slider ranges, `TextEdit` and `positioned_text` value/caret/line
  ranges, modal background pruning, and automatic omission of `secure` text and unlabelled layout
  wrappers. Icon-only buttons require `.label(..)` (or `.help(..)`).
- **Composite actions & testing:** `El::on_a11y_action` handles bubbled actions on
  container-managed widgets (`listbox`, `tree`, `grid`, `menu`, `tablist`). Inspect trees with
  `--tree` or `Runtime::accessibility_json`, and trigger assistive actions in tests with
  `Runtime::accessibility_action`.

## Launching fast

Run `scripts/app-audit <repo>` to scan an app for common startup and frame-budget pitfalls.

- **Prewarm GPU & shaders:** call `hobel::prewarm_gpu()` first in `main` on macOS (or
  `prewarm_gpu_on(GpuBackend::Wgpu)` when opting out of the default native `metal-backend`). Hobel
  ships precompiled `.metallib` shaders on macOS/iOS native Metal (refresh with
  `scripts/precompile-metal-shaders.sh` after editing WGSL) and precompiled DXBC uber shaders on
  Windows. Opt into background effect compilation after first present with `App::prewarm_effects`.
- **CPU-first startup (`CpuFirst`):** on Windows, Linux, and full-window web pages, opaque windows
  paint frame 1 immediately on `CpuPainter` / 2D canvas and hand over to the GPU in the background
  (`CpuFirst::Auto`, overridable via `HOBEL_CPU_FIRST`), staying on `CpuPainter` at idle when only
  software adapters (WARP, lavapipe) exist.
- **Defer non-visual startup to `on_ready`:** network, indexing, tray icons, and secondary windows
  belong in `App::on_ready`, which runs after frame 1. Land post-launch state within the first
  second via `tx.instant()` so startup stays still and holds at most two drawables.
- **Zero work at rest:** `poll` must return `true` only when visible state changed, and custom
  `Compositor::animating` must return `false` once settled. Resting windows release spare layouts,
  images, and GPU targets after 10 s idle (and call `malloc_trim(0)` once off-thread on
  Linux/glibc; disable with `App::trim_heap_at_rest(false)`).
- **Desktop iteration & Windows installers:** reuse hidden launcher windows (`AppHandle::hide` /
  `show`), use `scripts/mac-app` with [`hobel-mac`](../hobel-mac/README.md) to swap rebuilt macOS
  bundles in place, and strip `__COMPAT_LAYER` (`Command::env_remove("__COMPAT_LAYER")`) when
  launching a Windows app from a `*-setup.exe` installer so `apphelp.dll` shims don't slow `main`.

## Agent tooling

Debug builds always include headless CLI flags; release builds opt in with
`features = ["tooling"]`. Headless runs use the real renderer and layout engine on a deterministic
virtual clock with no display server:

```sh
S=target/debug/settings
$S --list-scenes
$S --snap out.png [--scene light] [--at 0.4] [--settle] [--size 620x520] [--scale 2]
$S --tree tree.json [--settle]                 # elements, layout/drawn rects, styles, a11y tree
$S --script examples/settings/scripts/demo.json --frames 24 --every 3 --strip strip.png
$S --script examples/settings/scripts/demo.json --video demo.mp4 [--keys] [--pointer]
$S --trace run.jsonl                           # frame-by-frame motion trace for scripts/motion-audit
$S --window KEY --list-windows                 # select a secondary window or overlay
```

- **Headless integration tests:** `App::headless_runtime` drives clicks, keys, `TextEdit` input,
  timers, and layout/a11y assertions in `cargo test` without opening windows (`on_ready` is
  skipped unless `--realtime` is passed on the CLI).
- **Widget tests:** use `hobel::test::{By, TestApp}` and `app.click(By::role_and_name("button", "Open"))`.
  `app.query(By::text("Ready")).one()` checks uniqueness. Scope a selector with `.within(&panel)`
  or use `.include_hidden()` to include transparent and clipped elements. `app.pump_and_settle(duration)`
  advances the virtual clock and reports active motion and pending deadlines on timeout.
- **Live desktop inspection:** start `HOBEL_INSPECT=1 cargo run -p hello`. From another terminal,
  run `hobel inspect --snapshot`, `hobel inspect --highlight switch` or `hobel inspect --record 60`
  while clicking the switch. The app prints its local connection details. Only enable this for
  trusted clients: the snapshot includes window text. See [the CLI guide](../hobel-cli/README.md#inspect-a-running-app).
- **Playground (`App::playground`):** register component stories via `hobel-register` and launch
  with `--playground` to browse stories across themes, scales, and reduced motion, or snapshot
  them headlessly by story ID.

## Live Rust editing

Use [`hobel-cli`](../hobel-cli/README.md) (`hobel run`) for cross-platform hot-patching and
watch-and-restart, or `scripts/hobel-dev` / `scripts/hobel-hot` with the opt-in `hot` feature
(`hot = ["hobel/hot"]`, backed by Dioxus `dx` 0.7.10 and `subsecond::HotFn` in
`crates/hobel/src/hot.rs`):

```sh
hobel run                                       # via hobel-cli
scripts/hobel-dev --local settings              # workspace example on this machine
scripts/hobel-hot --manifest ../my-app/Cargo.toml --patch 'src/ui/**/*.rs'
```

- **Theme edits in desktop debug builds.** Set `mode = "restart"` and `tokens = "tokens.json"` under
  `[run]` in `Hobel.toml`. Register `AppHandle::watch_dev_tokens` from `App::on_ready` on one window.
  The CLI sends complete JSON string maps over a per-launch loopback connection. Validate the
  snapshot before updating state and return true only for a visible change. The next app drain
  applies the latest snapshot. Invalid files leave the previous theme in place. See the
  [mobile lab](../../examples/mobile-lab) for a color edit with a scrolled journal.
- **What patches live vs restarts:** function-body edits (free functions excluding `main`, and
  inherent `impl` methods) plus value-only `const` edits (when not used in layout/type/discriminant,
  `const fn`, `static`, or startup contracts) hot-patch in place while preserving `AppSpec::init`
  state, scroll positions, and active springs; `AppSpec::setup` and `OverlaySpec::setup` also
  re-run through the patch table before the view recommits (guard one-time work on app state), and
  panicking patched `setup`, `poll`, `on_key`, or `view` callbacks fall back to startup.
  Signature, struct/type, `static`, layout-determining `const`, import, trait-impl, or dependency
  edits require a restart (`--local` and `scripts/hobel-hot` rebuild and relaunch automatically,
  starting fresh from `AppSpec::init` unless the app opts into `App::dev_state(save, restore)`).
- **Headless live loop:** pass `-- --snap-on-patch out.png --hot-control control.json` to emit a
  fresh PNG + `.json` tree on every patch or atomic JSON control command (`tap`, `scroll`,
  `pause`, `step`).
