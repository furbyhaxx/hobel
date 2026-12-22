---
name: "hobel-performance"
description: "Measure, diagnose, and optimize Hobel application performance: 120 Hz frame pacing, mixed virtual viewports, anchored overlays, scroll/input jank, cold-start latency, idle CPU/GPU drain, paint-reuse mismatches, and memory/cache footprint. Use on top of the hobel skill (and alongside rust-performance) for a Hobel optimization pass, stutter/hitch diagnosis, slow startup, high idle memory/battery use, or pre-release performance audit using hobel audit, HOBEL_PAINT_KEEP_STRICT=1, --profile perf paired medians, --trace, and scripts/motion-audit."
license: "MIT"
compatibility: "OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, GitHub Copilot"
metadata:
  version: "1.1.0"
  created: "2026-12-13T20:48:00+01:00"
  updated: "2026-12-13T20:48:00+01:00"
  verified: "2026-12-13"
  owner: "hobel"
  delete-when: "Hobel performance tooling or profiling workflows materially change without refreshing this skill."
  keywords: "hobel,viewport-benchmark,section-geometry,performance,120hz,profiling,jank,startup,cold-start,idle,memory,paint-reuse,motion-audit,live-values,virtual-rows"
---

# Hobel Performance

General Hobel conventions live in `hobel`; general Rust CPU/RSS profiling (`samply`, `perf`, `heaptrack`, `hyperfine`, `criterion`) lives in `rust-performance`. Load this skill on top of `hobel` for Hobel-specific frame-loop, cold-start, motion, paint-reuse, and GPU/idle optimization passes.

## Target budgets (Hobel guide values)

| Metric | Target |
| --- | --- |
| Cold process -> first presented frame | Desktop p50 <= 150 ms (<= 50 ms `CpuFirst`), Mobile p95 <= 250 ms |
| Input -> presented frame (120 Hz) | p50 <= 8.3 ms, p95 <= 16.7 ms; CPU dispatch -> submit p95 <= 4 ms |
| 1,000 spring-animated quads at 120 Hz | CPU p95 <= 4 ms, GPU p95 <= 4 ms, < 0.1% missed presents |
| 1M-row virtualized list | CPU p95 <= 1–2 ms, <= 200 realized rows |
| At rest (idle window) | 0 animation ticks, 0 GPU submissions, <= 50 MiB desktop RSS |

## Workflow

1. **Run the static & strict checks first (seconds):**
   ```sh
   hobel audit --strict
   hobel test --headless            # sets HOBEL_PAINT_KEEP_STRICT=1
   ```
   Fix every `hobel audit` finding and every `hobel: paint keep ...` mismatch before profiling — these catch the most common 10x self-inflicted slowdowns immediately.
2. **Baseline on `--profile perf` (never debug):**
   - Take measurements from `--profile perf` (or release with line tables); compare **paired, alternating runs by median** and keep outliers.
   - Explicitly note what a headless number omits (GPU upload, swapchain acquire, OS presentation).
   - Record frame traces with `--trace run.jsonl` (or `--native --trace` on real windows) and run `scripts/motion-audit` on motion-heavy flows. For the Fluent gallery, `scripts/motion-audit/run.sh target/motion-audit fluent` records the popover, drawer and loading scenes with normal and reduced motion, writes per-stage timings to `*.frames` and checks all six traces with `--fail`.
   - On desktop, inspect live frame causes ("why did this frame run?", rebuilt/laid-out/repainted counts) with `HOBEL_INSPECT=1` + `hobel inspect --record 120 --duration-ms 2000`.
3. **Fix the single biggest measured bottleneck first:**
   - Confirm whether the cost is in **view rebuilds**, **Taffy layout/text shaping**, **paint/instance upload**, **GPU pass splits (blur/layers)**, **cold-start sync work**, or **idle wake loops** (see [references/culprits-and-profiling.md](./references/culprits-and-profiling.md)).
   - Change one lever at a time and re-measure on the identical workload.
4. **Verify correctness and keep the proof:**
   - Re-run `hobel audit --strict`, `hobel test --headless` (`HOBEL_PAINT_KEEP_STRICT=1`), and `scripts/motion-audit` (when touching motion), and report before/after paired medians plus any remaining gap.

### Mixed scrolling and live edits

- Inspect `Runtime::section_geometry(stack_key, section_index)` after a frame. Check mounted ranges, visible extent and pinned overlap across jumps and height changes. Apply `.virtual_rows_version(...)` only when the version changes with key order and membership.
- In a Hobel checkout run `cargo run --profile perf -p mobile-lab --example viewport_bench --features hobel/tooling` and `bash scripts/motion-audit/run.sh target/motion-audit sections`. Compare paired frame times, peak nodes and commit counts. A follower should move without additional commits or layout. Verify hits and accessibility after scrolling it out of the clip.
- For debug reload, time the edited file through the first `App::on_frame_drawn` containing the new value. Report detection, socket delivery and rendering separately where available. Display scanout and physical refresh cadence need device measurements.

### Read on demand

| Task | Read |
| --- | --- |
| Symptom -> Hobel culprit catalog, `hobel audit` rules, cold-start ladder, Android TBDR & GPU memory tips | [references/culprits-and-profiling.md](./references/culprits-and-profiling.md) |
