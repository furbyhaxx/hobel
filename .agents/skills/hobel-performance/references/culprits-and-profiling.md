# Hobel Performance Culprits & Profiling Reference

Read this reference when diagnosing a measured Hobel performance issue (scroll jank, view rebuild storms, slow cold start, idle battery drain, memory growth, or Android GPU stalls).

## What `hobel audit --strict` catches automatically

| Audit rule | Why it hurts | Fix |
| --- | --- | --- |
| `virtualize over built rows` | Builds all `El` rows upfront before virtualizing | Use `El::virtual_rows` (or `virtual_grid`, `virtual_sections`) and build each row inside its closure. |
| `blocking call near view/poll/init` | Stalls the UI thread on disk/network/process I/O | Move to `App::on_ready`, `hobel::task::spawn`, `hobel::task::serve`, or `hobel::Latest<T>`. |
| `wake_after <= 33 ms, unconditional` | Polling loop burns CPU/GPU at idle | Wait on events/wakers or gate timers on active work; return `false` from `poll` at rest. |
| `layout rect read for one size` / `window_layout read` | Invalidates and rebuilds `view` on every scroll frame | Use `Cx::layout_size(key)` or `Cx::layout_with(key, ..)`. |
| `layout handler without live_only` / `hover kept in state` | Forces full commit/layout on pointer move or scroll | Drive continuous updates via `Live<T>` + `Tx::live_only()`, and use `.hover_fill(..)` / `.press_fill(..)` instead of storing how something looks while hovered in `S`. What a chart or hover card reports (`.on_hover(\|s, item\| ..)`) belongs in `S` and isn't flagged. |
| `instant scroll stepped by wake_after` | Rebuilds and janks manual scroll animations | Use `Tx::scroll_to` (built-in spring/momentum) or `Live<f32>`. |
| `static map cache with no eviction in file` | Unbounded RSS growth over long sessions | Bound caches in **both** entry count and decoded pixel bytes. |

## Measured symptom -> focused Hobel fix

| Symptom | First check | Focused fix |
| --- | --- | --- |
| **Scroll or drag drops below 120 Hz** | `hobel inspect --record 60` -> check `rebuilt` / `laid_out` counts during scroll | Eliminate view rebuilds: swap `.layout()` -> `Cx::layout_size`, move scroll-linked transforms/headers to `Live<T>` + `Tx::live_only()`, wrap stable subtrees in `hobel::memo(key, version, || ...)`, and switch long lists to `El::virtual_rows`. |
| **Animation pops or stutters on launch** | `--trace` on first 1 s | Move non-visual init into `App::on_ready`, land post-launch state within the first second using `tx.instant()`, call `hobel::prewarm_gpu()` first in `main` on macOS, keep `CpuFirst::Auto` on Windows/Linux/web. |
| **Idle window still draws / drains battery** | `hobel inspect --record 60` while untouched, or `HOBEL_TRACE` | Ensure `poll` returns `true` *only* when visible state changed, cancel finished `wake_after` timers, return `false` from custom `Compositor::animating` when settled, and avoid writing diagnostic files on idle timers. |
| **Paint-reuse self-check fails (`hobel: paint keep ...`)** | `HOBEL_PAINT_KEEP_STRICT=1 cargo test` | Fix unstable keys, unversioned `memo` capturing changed theme/state, or layout/paint side effects that mutate state mid-pass. |
| **High RSS / memory creep** | Compare idle vs loaded RSS; inspect `procwatch` / `examples/hello-floor` | Bound decoded image/glyph caches by **decoded pixel bytes** (`w * h * 4`), use `ImageCache::load_scaled`, release disposable caches in `App::on_rest` / `App::on_memory_warning`, and keep `App::trim_heap_at_rest(true)` (default). |
| **Android frame drops / thermal throttling** | Trace on device (`--native --trace`, `adb shell dumpsys gfxinfo`) | Avoid unnecessary `El::backdrop_blur` / `TopAppBar::frosted(true)` (prevents mid-frame TBDR render-pass splits and keeps UBWC/AFBC active by avoiding `COPY_SRC`), keep default `Classic` R8 glyph atlas on frame 1, and rely on Hobel's persistent `PipelineCache` and selective `VK_KHR_incremental_present`. |

## Benchmarking hygiene

- Always benchmark with `--profile perf` (reference scripts: `scripts/bench-ui.py`, `scripts/bench-startup.py`, `scripts/bench-live.py`, `examples/launch-floor`, `examples/hello-floor`, `examples/motion-bento`).
- Run paired, alternating A/B trials and compare medians while reporting outliers.
- Never extrapolate headless CPU time to GPU present latency; note what headless omits (upload, shader compile, swapchain present).
