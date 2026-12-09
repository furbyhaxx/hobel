---
document:
  type: "plan"
  id: "PLAN-0004"
  title: "Out-of-the-box performance for large apps and Android"
  description: "Make naive Rune apps fast by default across Android, desktop, and heavy trees without manual memo/live/workarounds"
  status: "draft"
  revision: 3
  created_at: "2026-12-09T09:33:00+01:00"
  updated_at: "2026-12-09T11:30:00+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 3
      reason: "completed Slice 3 (.hit() shift + Android selective partial damage), Slice 4 (Choreographer frameTimeNanos, off-UI-thread Android PresentWorker, skipped Android post-encoder poll), Slice 5 (Navigator memoized prev_entry, ListView::builder, fixed-size relayout boundaries), and Slice 6 (compact Android plain-rect/simple-glyph shaders)"
      changes: ["updated progress"]
---

## Goal

Make an unoptimized, idiomatic Rune app—including large, dense screens and Android apps built with `rune-kit`—deliver smooth 60/120 Hz frames and fast cold start **out of the box**, beating or matching Flutter without requiring the app author to discover `memo`, `virtual_rows`, `Tx::live_only()`, `FontSmoothing`, or custom mobile overrides.

## Progress

- **Done:**
  - Cross-platform `examples/perf-lighthouse` benchmark app (desktop, Android, web) with 5 workloads and live FPS/p50/p95/p99/jank HUD.
  - **Slice 1:** Android/iOS default `FontSmoothing::Off` (Classic R8 atlas, no frame-1 Windfoil compile freeze), persistent on-disk Vulkan `PipelineCache` (`crates/rune/src/render/pipeline_cache.rs`), pinned pipelines enabled for isolated layers sharing `self.format`, `PaintKeep` real copy enabled in non-test debug runs, and optimized dev dependencies in `scripts/android_app.py`.
  - **Slice 2:** 8-bit `Rgba8Unorm` isolated layers on Android, demand-driven `COPY_SRC` on Android swapchains (preserves UBWC/AFBC), `NavigationBar`/`TopAppBar` default translucent fill without live backdrop blur (`.frosted(true)` opt-in), and `Navigator` `Slide` transition without full-screen opacity layer.
  - **Slice 3:** Rounded-clipped cards (`clip_radius`/`clip_corners`) and `.hit()` items eligible for scroll-translated `PaintKeep` shift reuse at fractional Android scales (`2.625`/`2.75`/`3.0`/`3.5`), plus selective partial damage (`< 15%` screen area threshold + `VK_KHR_incremental_present`) on `AndroidSurface`.
  - **Slice 4:** Batched Android `MotionEvent` history (`nativeTouchBatch`), Android `step_before_acquire`, `App::on_frame_encoded` wired on Android pages, Choreographer `frameTimeNanos` handoff into `FrameClock` (`choreographer_frame_target`), off-UI-thread Vulkan `finish`/`submit`/`present` via `PresentWorker` on Android (`THREAD_PRIORITY_DISPLAY`), and skipped unnecessary per-frame Vulkan `device.poll(Poll)` on Android (`should_poll_after_encoder`).
  - **Slice 5 (core):** `rune-taffy::LayoutStore` visual-only layout skip and strict fixed-size clipped/scrolling relayout boundaries, auto-memoized underlying `prev_entry` route in `Navigator`, and virtualized-by-default `rune_kit::ListView::builder`.
  - **Slice 6 (Android fast-path shaders):** Dedicated compact vertex+fragment shaders for Android `ANDROID_PLAIN_RECT` (3 flat vec4 outputs) and `ANDROID_SIMPLE_GLYPH` (3.25 flat vec4 outputs + unit-gamma `pow` bypass), verified with Naga validation.
- **Now:** Measure `examples/perf-lighthouse` before/after on desktop & Android, then decide whether remaining long-horizon Slice 5/6 items (offscreen naive-list text culling, precompiled SPIR-V, single-submit Vulkan HAL) are needed based on live profiler numbers.
- **Next:** Re-measure `perf-lighthouse`, run workspace verification gate, and merge `feat/out-of-the-box-perf`.

## Non-goals

- Do not rewrite Rune into a reactive signal graph or view macro DSL (`PLAN.md` §2 tenet 4: plain Rust functions returning `El`).
- Do not remove the Kotlin OS bridge (`dev.rune.*`): IME, accessibility, insets, services, providers, and system pickers stay in Kotlin; only hot-path frame pacing and input batching move/streamline.
- Do not drop Windfoil or backdrop blur as opt-in capabilities; keep them working and tested when explicitly requested or supported cheaply.

---

## Slice 1 — Eliminate Android cold-start & frame-1 traps (Immediate, highest ROI)

### Current behavior

1. `crates/rune/src/platform/android/surface.rs:411-414` starts Android renderers on `Renderer::try_new_classic` specifically to avoid Adreno 6xx register spills on Windfoil.
2. `crates/rune-text/src/raster/coretext_match.rs:75-81` defaults `FontSmoothing` to `WindfoilChromium` everywhere except macOS (`FontSmoothing::classic() != On`), including Android. On frame 1, the first glyph creates outline records, so `crates/rune/src/render/upload.rs:403-408` synchronously upgrades `Uber::Classic -> Uber::Windfoil` on the Android UI thread, recreates and invalidates atlas textures, compiles the monolithic Windfoil WGSL via Naga + Vulkan driver, and spawns a background compile of 9 Android pinned pipelines (`crates/rune/src/render/variant.rs:62-79, 510-525, 692-700`).
3. `crates/rune/src/render/device.rs:309-313` never requests `wgpu::Features::PIPELINE_CACHE` on Vulkan, and `crates/rune/src/render/pipelines.rs:226` always passes `cache: None`. Every cold launch recompiles every WGSL shader from scratch.
4. `crates/rune/src/runtime/paint/keep.rs:462, 479, 665` disables `PaintKeep` copying whenever `cfg!(debug_assertions)` is true (painting fresh and diffing byte-for-byte on every frame in dev builds), and `scripts/android_app.py:446-470, 1019` defaults Android builds to unoptimized `debug` (`opt-level = 0`), making local Android testing orders of magnitude slower than release.

### Change

1. **Android default `FontSmoothing`:**
   - In `crates/rune-text/src/raster/coretext_match.rs`, change `FontSmoothing::default()` on `target_os = "android"` (and `target_os = "ios"`, where CoreText/Classic already avoids Windfoil) to `FontSmoothing::Off` (CPU R8 glyph atlas, matching `AndroidSurface::new_renderer`'s Classic intent). Keep `FontSmoothing::WindfoilChromium` / `Slug` selectable via `App::font_smoothing(...)` / `TextSystem::set_font_smoothing(...)`.
   - Verify `crates/rune/src/render/upload.rs:403` never triggers `Event::OutlinesWanted` during a normal Android boot.
2. **Persistent Vulkan `PipelineCache` on disk:**
   - Request `wgpu::Features::PIPELINE_CACHE` in `crates/rune/src/render/device.rs:309` when advertised by the adapter.
   - Add a small pipeline-cache persistence module in `crates/rune/src/render/` (using `rune-core`'s cache directory; no `std::fs` on `wasm32`, no UI-thread I/O in the frame loop): load cached bytes once during GPU/renderer startup (or async pre-read on Android `nativeInit` from `context.cacheDir`), pass `Some(&pipeline_cache)` into every `create_render_pipeline` call (`pipelines.rs`, `variant.rs`, `backdrop_blur.rs`, `layers.rs`, `damaged.rs`), and flush updated `cache.get_data()` once on a background thread after pinned/effect pipelines finish compiling and on lifecycle pause/exit.
   - Key the cache file by `(adapter vendor_id, device_id, driver_info, shader_source_blake3, format)` so driver updates or shader edits invalidate cleanly.
3. **Allow Android pinned pipelines on Classic and inside layers:**
   - Ensure `start_pinned` runs for `Uber::Classic` on Android right at `Renderer::try_new_classic` (already supported by `pinned_android_wgsl(kind, false)`), and lift the `target.is_none()` restriction in `crates/rune/src/render/draw.rs:154` by caching pinned pipelines for the layer target format as well (see Slice 2: when mobile layers use `Rgba8Unorm`, they share the exact same pinned pipeline set as the main surface with zero extra compiles).
   - Relax `few_runs` in `crates/rune/src/render/draw.rs:186` on Android (or sort/evaluate threshold for mobile tile GPUs where monolithic uber-shader register pressure hurts far more than a pipeline bind).
4. **Stop crippling dev/debug builds:**
   - In `crates/rune/src/runtime/paint/keep.rs`, gate the "repaint instead of copy and verify" mode behind `cfg!(test)` or an explicit opt-in env var (`RUNE_PAINT_KEEP_VERIFY=1` / `RUNE_PAINT_KEEP_STRICT=1`), so normal `debug_assertions` app runs actually execute `PaintKeep` copy and `shift::copy_shifted`.
   - In `scripts/android_app.py` (and `Cargo.toml` profile documentation), add a fast-dev Android profile (`--profile android-dev` or default `opt-level = 2` for dependencies / workspace when targeting Android) so `rune android run` without `--release` is still usable on a phone while keeping fast incremental compiles and backtraces.

### Verification

- Unit tests: `cargo test -p rune-text font_smoothing`, `cargo test -p rune paint::keep`, `cargo test -p rune render::variant`.
- Strict paint check stays green: `RUNE_PAINT_KEEP_STRICT=1 cargo test -p rune paint::keep`.
- Android measurement on emulator/device (`examples/android-gallery`): compare cold launch to first frame, frame-1 stall, and steady frame time before vs. after (confirm `uber == Classic` on frame 1, zero Windfoil upgrade, and warm launch shader compile < 5 ms via `PipelineCache`).

### Done when

- Default Android boot stays on `Uber::Classic` with zero mid-frame shader upgrade.
- Second cold launch on Android loads Vulkan pipelines from disk `PipelineCache`.
- `PaintKeep` copies in non-test dev runs; `RUNE_PAINT_KEEP_STRICT=1` still verifies byte-for-byte.

---

## Slice 2 — Mobile TBDR-friendly renderer and `rune-kit` defaults

### Current behavior

1. `crates/rune/src/render/layers.rs:16, 651` hardcodes `FORMAT = Rgba16Float` (8 bytes/pixel) for every isolated layer and blur scratch texture on all platforms, even when the surface is 8-bit SDR (`Rgba8Unorm` / `Bgra8Unorm`).
2. `crates/rune/src/window/surface.rs:326` unconditionally adds `TextureUsages::COPY_SRC` to the swapchain, which disables lossless framebuffer compression (UBWC on Adreno, AFBC on Mali) even when no backdrop blur or readback exists.
3. `crates/rune-kit/src/mobile/scaffold.rs:24-30, 127, 147, 404-424` defaults `NavigationBarStyle` to `Floating` with `backdrop_blur(20.0)` + `continuous_corners()` + `clip_rounded(999.0)` + `elevation.floating`, and `TopAppBarStyle::Overlay` adds `backdrop_blur(14.0)` on each pill. Every `backdrop_blur` calls `ActivePass::split` (`crates/rune/src/render/pass.rs`), ending the main render pass, copying the swapchain, running a multi-pass `Rgba16Float` pyramid, and reloading the main pass with `LoadOp::Load`—the worst possible pattern on mobile TBDR GPUs.
4. `crates/rune-kit/src/nav/view.rs:131-162, 220-222` combines `Transition::offset` with `Transition::opacity()` on the full-screen `top_layer` during `NavTransition::Slide` (forcing a full-screen offscreen `Rgba16Float` layer render + composite every frame of a push/pop) and eagerly renders the full `prev_entry` route tree underneath on every commit even when no predictive-Back gesture is active and the top route is opaque.

### Change

1. **8-bit isolated layers on SDR mobile (and optional everywhere SDR):**
   - In `crates/rune/src/render/layers.rs`, replace the hardcoded `FORMAT = Rgba16Float` constant with a renderer-selected `layer_format(&self) -> wgpu::TextureFormat`: use the surface's 8-bit format (`self.format` / `Rgba8Unorm` or `Rgba8UnormSrgb` matching `srgb_blend`) when not in wide-color/HDR mode on Android (and evaluate globally for SDR after checking `layer_filter_tests` and `rune-ref` precision tolerances).
   - Bonus: when `layer_format == self.format`, isolated layers reuse `self.pipeline` and Android's pinned pipelines directly (`draw.rs:154`) without extra pipelines or format conversions.
   - Similarly, use 8-bit pyramid targets in `crates/rune/src/render/backdrop_blur.rs` for SDR mobile surfaces (halving blur bandwidth).
2. **Demand-driven `COPY_SRC` on Android swapchains:**
   - Do not add `COPY_SRC` to Android's swapchain configuration by default (`crates/rune/src/window/surface.rs`, `crates/rune/src/platform/android/surface.rs`), preserving UBWC/AFBC tile compression.
   - Reconfigure the swapchain with `COPY_SRC` lazily on the first frame that actually emits a `KIND_BACKDROP_BLUR` / effect backdrop / capture request (or expose an `AppSpec` builder hint so apps using blur avoid even a one-time reconfigure).
3. **TBDR-friendly `rune-kit` mobile defaults:**
   - Keep `NavigationBarStyle::Floating` visually refined without forcing a live per-frame `backdrop_blur(20.0)` pass on Android/low-power GPUs: default mobile `NavigationBar` and `TopAppBar` to translucent elevated fill (matching iOS/Android crisp surface tint) unless the app/theme opts into live glass blur (or when a cheap native/static blur is available). Keep `backdrop_blur` opt-in via a builder method (e.g. `.frosted(true)` / theme token `Kit::live_blur`).
   - In `crates/rune-kit/src/nav/view.rs`:
     - Make `NavTransition::Slide` animate a full-width horizontal slide + subtle scrim without forcing full-screen `Transition::opacity()` on `top_layer` (eliminating the full-screen offscreen isolated layer during normal pushes/pops; keep `Fade` and `reduced_motion` crossfade using opacity).
     - Stop rebuilding and painting `prev_entry` on every commit when the top route is opaque and settled: only mount `prev_entry` while `back.active` (predictive-Back drag in progress) or while a push/pop transition is actively running (or wrap `prev_entry` in an automatic frozen `memo`/cached layer so resting state costs zero layout and zero GPU overdraw).

### Verification

- `cargo test -p rune render::layers render::backdrop` and `cargo test -p rune-kit nav mobile`.
- Visual check on Android (`examples/android-gallery`): capture screenshots before/after with `adb exec-out screencap` (or emulator `grim`) to verify navigation bar, top bar, sheets, and push/pop transitions look clean while render-pass count drops to 1 pass/frame during scroll and transitions.

### Done when

- A standard `Scaffold` + `NavigationBar` + `Navigator` screen renders in **1 render pass** on Android with zero `ActivePass::split`, zero `Rgba16Float` targets, and zero underlying-route overdraw at rest.

---

## Slice 3 — Android scroll fast path and partial damage

### Current behavior

1. `crates/rune/src/runtime/paint/shift.rs:95-97, 126-140, 276, 327-357`:
   - `is_pow2_scale` only treats `1.0`, `2.0`, `4.0` as exact power-of-2 scales; Android phones run at `2.625`, `2.75`, `3.0`, `3.5`. While `shift.rs` runs on non-pow2 scales with tighter `max_mag = 8192.0` and extra `grid(...)` rounding, `shift_vis` bails (`common_ok = false` or `shift_vis = false`) on any node with `clip_radius`, `clip_corners`, `clip` fade, or `vis_flags.hit()` (`shift.rs:126-140`)—which includes almost every rounded card and clickable list item in a real app!
2. `crates/rune/src/platform/android/surface.rs` runs `embed_frame::run_embed_frame` directly without `window::surface::damage::Damage` or `Renderer::arm_damage`. Even a blinking text caret or a small button hover redraws the entire 1080×2400 phone screen every frame.

### Change

1. **Broaden `shift.rs` eligibility for real app cards and rows:**
   - Support shifting subtrees containing `vis_flags.hit()` (shift their hit rects alongside `hits`, which `copy_shifted` already does at `shift.rs:500`).
   - Support shifting subtrees containing internal `clip_radius` / `clip_corners` (the rounded clip rect shifts rigidly by `(ddx_px, ddy_px)` just like `q.clip` in `shift_instance`, without coupling to an outer clip when the subtree stays inside `safe`).
   - Verify exact fractional-scale (`2.625`, `2.75`, `3.0`, `3.5`) shifting with `RUNE_PAINT_KEEP_STRICT=1` tests so scroll-translated reuse hits >90% of rows on realistic card lists (`rune-kit` list rows, cards, avatars, buttons) at Android scales.
2. **Wire partial damage + `VK_KHR_incremental_present` / Android dirty rects:**
   - Add `Damage` tracking to `AndroidSurface` (reusing `crates/rune/src/window/surface/damage.rs` and `Renderer::arm_damage` / `draw_armed`), gated cleanly when the surface supports `COPY_DST` or via `Blit` only when damaged area < threshold (measure on Adreno/Mali first: if keeping an extra full-screen retained texture + blit costs more than direct tile render on TBDR, use `VK_KHR_incremental_present` / scissor-cleared swapchain damage where supported, or enable retained partial damage only for small-area idle updates like carets/typing/streaming tokens where <15% of screen changes).

### Verification

- New tests in `crates/rune/src/runtime/paint/shift_tests.rs` at scales `2.625`, `2.75`, `3.0`, `3.5` with rounded-clipped cards and `.hit()` items under `RUNE_PAINT_KEEP_STRICT=1`.
- Measure `scroll_bench` and Android gallery scroll CPU time + kept-node ratio before/after.

### Done when

- Scrolling a list of rounded clickable cards at Android scales (`2.625`, `3.0`) reuses >90% of visible rows via `shift::copy_shifted` with zero strict-mode mismatches.
- Idle caret blink / single-field typing on Android avoids full-screen rasterization.

---

## Slice 4 — Android frame pacing, batched input, and off-UI-thread Vulkan submit

### Current behavior

1. `crates/rune/android/src/main/java/dev/rune/RuneView.kt` drops `Choreographer.doFrame(frameTimeNanos)` and calls `nativeFrame()` with no timestamp.
2. `RuneView.kt:619-645` invokes JNI `nativeTouch(...)` in a nested loop for every historical sample and every pointer (`history × pointerCount` JNI transitions per `MotionEvent`).
3. `crates/rune/src/platform/android/host/emit.rs` + `crates/rune/src/platform/embed_frame.rs` + `crates/rune/src/frame/host_step.rs` run the entire frame—`acquire()` (which blocks on `vkAcquireNextImageKHR`), app update/view/layout/paint, GPU upload, Vulkan command encoding, `vkQueueSubmit`, and `vkQueuePresentKHR`—synchronously on Android's UI thread. Acquiring the swapchain image *before* stepping the app stalls the CPU whenever the previous GPU frame hasn't retired.
4. `crates/rune/src/frame/host_step.rs:658-697` runs `device.poll(Poll)` on every single Vulkan frame, even on Android where Mesa ANV's desktop binding-table quirk does not apply.

### Change

1. **Pass `frameTimeNanos` and batch touch samples across JNI:**
   - Pass `frameTimeNanos: Long` from `Choreographer.doFrame` into `nativeFrame(frameTimeNanos)` (or drive vsync directly on a Rust thread via NDK `AChoreographer_postFrameCallback64` on API 29+ / `AChoreographer_postFrameCallback` on API 24+, keeping Kotlin only for OS/View callbacks).
   - Pack all historical + current pointer samples of a `MotionEvent` into a reusable primitive buffer (`FloatArray`/`LongArray` or direct `ByteBuffer`) and make **one** `nativeTouchBatch(...)` JNI call per `onTouchEvent`.
2. **Decouple Vulkan acquire/encode/submit/present onto a dedicated Rust render thread:**
   - Step 1 (low-risk, huge latency win): move `acquire()` *after* CPU step/paint on Android (so CPU layout/paint overlaps with the GPU finishing frame N−1 instead of blocking in `vkAcquireNextImageKHR` first), and hand off the immutable frame packet (`instances`, atlas dirty ranges, layer plan, target size) to a dedicated Rust raster/present thread owning the Vulkan `Surface` and `Queue`.
   - Step 2 (full `PLAN.md` §3 render thread for mobile & desktop): move retained presented tree + analytic spring/scroll sampling onto the display-link render thread so touch-driven scroll momentum and spring animations keep hitting 120 Hz even when the app thread is busy with a heavy commit or JSON/DB decode.
3. **Audit per-frame Vulkan `device.poll(Poll)` on Android:**
   - Gate `should_poll_after_encoder` (`crates/rune/src/frame/host_step.rs:658`) so Android only polls when needed (measure command-buffer pool memory on Adreno/Mali with and without pre-pass poll).

### Verification

- Android `adb shell dumpsys gfxinfo <pkg> framestats` (p50, p90, p95, p99 frame times and janky frame %) on heavy scroll + fling + active background state commit.
- Existing Android machine/lifecycle tests (`cargo test -p rune platform::android`) updated for batched touch and frame timestamp.

### Done when

- Zero per-sample JNI loops during touch drag.
- `vkAcquireNextImageKHR` and `vkQueueSubmit`/`vkQueuePresentKHR` never block the Android UI thread.
- Fling scroll stays at target refresh rate (60/120 Hz) during a simulated 20 ms app-thread stall.

---

## Slice 5 — Automatic scaling for large and heavy apps (without manual `memo` / `virtual_rows` everywhere)

### Current behavior

1. As documented in `research/38-view-rerun-and-commit-cost.md`, Rune runs the app's `view(&S, &mut Cx<S>) -> El` top to bottom on every state commit. Because Rust evaluates child expressions eagerly, any helper not wrapped in `memo(...)` rebuilds its entire `El` tree, re-flattens, re-runs Taffy layout checks, and diffs in `apply`.
2. Unvirtualized large lists (`col().scroll(...).children(...)`) build and lay out every offscreen child on every commit, and `El::virtualize` still builds every child eagerly inside `view` before discarding offscreen ones.
3. Heavy `rune-kit` components (`Markdown` with closures/Mermaid, `Table`, `ListView`, `CodeEditor`, `Diff`, `Scaffold` chrome, `TabBar`, `BottomSheet`) don't all automatically isolate themselves with internal `memo` / `virtual_rows` boundaries, and `Tx::live_only()` has to be remembered by app authors for continuous controls.

### Change

1. **Auto-memoize heavy `rune-kit` components by default:**
   - Extend the automatic `MemoCache` pattern proven on `Markdown::render` (`research/38-view-rerun-and-commit-cost.md`) to every heavy `rune-kit` container/widget that takes data or stable props (`TopAppBar`, `NavigationBar`, `Card`/`ListTile` groups, `CodeEditor`, `Diff`, `Chart`, `Mermaid`, `Table` rows, inactive `TabView` / `Navigator` routes).
   - Provide a `rune-kit` `ListView::builder(count, |index, cx| ...)` / `GridView::builder` backed directly by `El::virtual_rows` / `El::virtual_items` with automatic per-row height caching and `CommitKind::Remount` eligibility (making the easy, idiomatic mobile/desktop list API virtualized by default, like Flutter's `ListView.builder`).
2. **Structural fast-path in `commit` for large non-memoized trees:**
   - **Auto-subtree skip via cheap `El` / prop fingerprinting** or **scoped view regions** (`Cx::scope(key, |s, cx| ...)` / `El::region` with tracked read version or dirty flag): allow apps to partition a screen (header, sidebar, feed, composer, status bar) in 1 line so mutating one slice of `S` (e.g. typing in a composer or incrementing a badge) skips running other regions' closures entirely—not just skipping `apply`, skipping `view` + `flatten` + Taffy for untouched subtrees.
   - **Taffy dirty-subtree pruning:** when a commit only changes visual properties (color, opacity, fill, border, shadow, scroll offset) and no layout-affecting style or text metric changed, skip Taffy `compute_layout` entirely (visual-only commit path), and when layout *does* change inside a fixed-size container (`w`/`h` constrained, `overflow: hidden`/`scroll`), relayout only that container's subtree instead of the whole window root.
   - **Offscreen child culling during `apply` and `paint`:** for naive apps that put 500 items in a plain `.scroll()` `col()` without `virtual_rows`, skip `TextSystem` shaping and glyph emission for nodes completely outside the scroll viewport + overscan band (lazy shaping on first scroll-into-view, using estimated height until measured, or culling paint/text layout for offscreen nodes with known heights).
3. **Default continuous gestures to `live_only`:**
   - Audit built-in `rune-kit` sliders, scrollbars, sheets (`BottomSheet`), drawers, and swipe controls to ensure 100% of drag frames use `Live<T>` + `Tx::live_only()` with zero view commits during drag.

### Verification

- Add a "naive heavy app" benchmark to `layout_text_cost` / `scroll_bench`: a 2,000-node screen with header, sidebar, bottom bar, rich cards, and a 500-item list with **zero** manual `memo` calls—typing in a search input or toggling one item must stay `< 1.5 ms` commit CPU p95 on desktop and `< 4 ms` on a mid-range Android CPU.

### Done when

- Visual-only commits skip Taffy layout completely.
- Fixed-size scroll/clip containers act as relayout boundaries.
- `rune-kit` provides virtualized-by-default lists and auto-memoized chrome/routes; naive heavy-screen benchmark meets frame budget without hand-tuned `memo` calls.

---

## Slice 6 — Shader efficiency and Vulkan/wgpu submission overhead (Longer-term headroom)

### Current behavior

1. `crates/rune/src/shaders/shader.wgsl` passes 8×`vec4` flat interpolants per quad, performs 4 manual `textureLoad` taps instead of a hardware bilinear sampler, runs `pow(cov, i.params.w)` per glyph pixel, and computes `atan2` for continuous corners.
2. `research/35-wgpu-vulkan-dx12-cost.md` measured `wgpu` Vulkan per-frame CPU overhead at 2 `vkQueueSubmit`s, 5 command buffers, 4 barriers, recreated `VkImageView`/`VkFramebuffer`s, and ~81 heap allocations/frame.

### Change

1. **Fragment shader slimming for mobile GPUs:**
   - Replace manual 4-tap `textureLoad` filtering with hardware linear `textureSampleLevel` for images and scaled glyphs where UV clamping permits.
   - Move glyph gamma/contrast curve (`pow(cov, i.params.w)`) into a tiny 1D LUT or fast rational approximation (or pre-bake standard text gamma into the R8 atlas when `params.w` matches the default) to eliminate per-fragment transcendental `pow` on Adreno/Mali.
   - Replace `atan2` in continuous-corner SDF with an algebraic/polynomial approximation (or LUT) matching `rune-ref` within 1/255.
   - Compact vertex-to-fragment payload in Android's specialized fast-path shaders (`ANDROID_PLAIN_RECT_FS`, `ANDROID_SIMPLE_GLYPH_FS`) using dedicated minimal vertex outputs (4 vec4s instead of 8+ flat vec4s) to cut interpolator bandwidth and register count in half.
2. **Precompile SPIR-V / reduce `wgpu` Vulkan churn:**
   - Ship precompiled SPIR-V (or build-time Naga-validated SPIR-V) for core + Android pinned shaders to skip runtime WGSL parsing + Naga IR lowering on cold start, complementing Slice 1's `VkPipelineCache`.
   - Evaluate extending `crates/rune-gpu` (or upstreaming/patching `vendor/wgpu-hal`) to cut per-frame Vulkan overhead: collapse staging + render into 1 `vkQueueSubmit` / 1 command buffer per frame, cache swapchain `VkImageView`s across frames, and eliminate per-frame heap allocations in the Android hot path (similar to how `metal-backend` solved macOS overhead in `research/34-own-gpu-plan.md`).

### Verification

- Pixel parity against `crates/rune-ref` (`cargo test -p rune-ref` and `cargo test -p rune pixel_check`).
- GPU fragment time (timestamp queries / Snapdragon Profiler / AGI) and CPU submit time on Android before vs. after.

### Done when

- Android simple-glyph and plain-rect fragment cost and Vulkan CPU submission time drop measurably (target: < 0.5 ms CPU submit, 1 `vkQueueSubmit`/frame, zero visual regressions against `rune-ref`).
