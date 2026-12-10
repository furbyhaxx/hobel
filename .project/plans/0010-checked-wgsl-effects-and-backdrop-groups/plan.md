---
document:
  type: "plan"
  id: "PLAN-0010"
  title: "Checked user-authored WGSL effects and grouped backdrop blur capture"
  description: "Upgrade El::shader with build-time WGSL validation, checked Rust-to-GPU uniform layouts, explicit filter reach for partial damage, and idle-stop; add BackdropGroup to coalesce sibling backdrop blur captures."
  status: "draft"
  revision: 4
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-10T19:13:43+01:00"
  created_by: "nukii"
  updated_by: "Hobel"
  changelog:
    - revision: 4
      reason: "Add typed shader parameters and clarify the remaining effect boundaries"
      changes: ["Record the runtime layout contract and test-only WGSL verification"]
---

# Checked user-authored WGSL effects and grouped backdrop blur capture

## Outcome

App and component authors can attach custom WGSL effects (`El::shader`) with compile-time/registration-checked Rust uniform structs, automatic clipping inheritance, accurate partial-damage expansion for neighborhood filters, and automatic idle-stop when offscreen or static. Sibling frosted surfaces (such as frosted list rows or toolbars) can opt into a shared `BackdropGroup` so Hobel captures and blurs the backdrop once instead of per element.

## Progress

- **Done** — Existing shader pipeline, damage and backdrop blur infrastructure; `ShaderSpec::uses_time` uses the existing visibility-gated shader clock. Typed parameters check descriptor packing at runtime, and Naga compares WGSL fields in tests.
- **Now** — Finish Slice 1 validation, including offscreen and clipped clocks, and implement filter reach. `crates/hobel/src/render/layers.rs` must include shader reach in layer input bounds as well as expanding redraw and presentation damage; otherwise neighborhood samples near clips and viewport edges are lost.
- **Next** — Slice 2: `BackdropGroup` shared backdrop capture and identical-blur coalescing. Capture and pyramid execution live in `crates/hobel/src/render/backdrop_blur.rs`; move planning into `backdrop_group.rs` without growing that file past its ceiling. Reuse must be scoped to the active pass (`crates/hobel/src/render/pass.rs` and `crates/hobel/src/render/draw.rs`), including partial draw ranges and interrupted passes; overlapping output rectangles are not the only hazard when a later blur samples an earlier output.
- **Later** — Slice 3: `hobel-ref` CPU fallback/diagnostics and WebGL2/Metal capability reporting.

## Current behavior and entry points

| Area | Current files |
|---|---|
| Element shaders | `crates/hobel/src/render/element_shader.rs`, `crates/hobel/src/render/element_shader_tests.rs`, `crates/hobel/src/render/shader_check.rs` |
| Damage & partial present | `crates/hobel/src/render/damaged.rs`, `crates/hobel/src/render/damaged_effect_tests.rs` |
| Backdrop blur & layers | `crates/hobel/src/render/layers/plan.rs`, `crates/hobel/src/render/layers/encode.rs`, `crates/hobel/src/shaders/backdrop_blur.wgsl` |
| Compositor | `crates/hobel/src/compose.rs` |
| CPU reference oracle | `crates/hobel-ref/src/` |

Today `El::shader` accepts checked typed parameters but does not declare neighborhood sampling reach. `ShaderSpec::uses_time` opts into the visibility-gated clock. Each `El::backdrop_blur` captures its own backdrop pyramid even when sibling cards share the same background.

## Slice 1 — Checked `ShaderParams`, filter reach, and idle-safe time

**Goal:** make `El::shader` safe, ergonomic, and partial-damage-correct across `wgpu`, native Metal, and WebGL2.

- [ ] Add a `ShaderParams` trait (with optional derive or explicit descriptor) describing field names, WGSL types, byte offsets, and uniform alignment; check the Rust layout at registration and validate it against the parsed Naga WGSL module in tests. A public build-time checker needs its own build-time mechanism, not `#[cfg(test)]` code in the library.
- [ ] Add `ShaderSpec::filter_reach(px: f32)` and `ShaderSpec::uses_time(bool)` builder methods (respecting Hobel's no-breaking-pub-field rule):
  - Expand partial-damage dirty rects in `render/damaged.rs` by `filter_reach` when a shader samples neighboring pixels (blur, lens, chromatic aberration).
  - Automatically pause time-driven frame requests when a `uses_time(true)` element is clipped out, scrolled offscreen, hidden, or occluded — restoring zero-idle-work guarantees.
- [ ] Document and test premultiplied alpha, linear-vs-sRGB blend flag, and inherited rounded/continuous-corner clipping (`clip.wgsl`).

**Tests:**
- `crates/hobel/src/render/element_shader_tests.rs`: mismatched uniform field offset/type fails cleanly with diagnostic; valid struct passes.
- `crates/hobel/src/render/damaged_effect_tests.rs`: neighborhood shader expands dirty rect by `filter_reach`; offscreen `uses_time(true)` shader requests 0 frames.

**Done when:** custom WGSL effects validate their Rust uniform struct against Naga, never corrupt partial-damage edges, and never burn GPU frames when scrolled offscreen.

## Slice 2 — `BackdropGroup` shared backdrop capture

**Goal:** let related frosted elements share one backdrop capture (and one blur pyramid when blur radius/tint match) without breaking z-order or overlap correctness.

- [ ] Add `El::backdrop_group(key: impl Into<Key>)` builder method.
- [ ] Extend `crates/hobel/src/render/layers/plan.rs` to group consecutive/compatible backdrop blurs sharing a `backdrop_group` key when no intervening opaque/translucent draw invalidates the shared region.
- [ ] Compute the union bounding box only when its area is cheaper than separate captures (guard against huge sparse unions costing more fill rate than two small captures).
- [ ] Document and enforce overlap safety: overlapping grouped elements fall back to separate captures rather than producing double-blurred or stale artifacts.
- [ ] Add GPU pass-counter test (`--features hobel/test-gpu-counters`) proving 10 sibling frosted rows in one `BackdropGroup` emit 1 blur pyramid pass instead of 10, plus a pixel-diff test comparing grouped vs ungrouped output.

**Done when:** GPU counter tests confirm pass reduction, pixel diffs match ungrouped rendering within tolerance, and sparse/overlapping edge cases fall back safely.

## Slice 3 — Backend parity and `hobel-ref` diagnostics (sparse)

- Ensure precompiled/validated shader error reporting surfaces clearly on `metal-backend`, `wgpu`, and `webgl` (reporting unsupported features cleanly instead of panicking).
- Add a deterministic placeholder/warning mode in `hobel-ref` so CPU golden tests remain explicit about custom GPU shader regions.

## What not to do

- Never break the fast path of Hobel's 128-byte uber-quad pipeline for elements that do not use custom shaders.
- Never silently batch overlapping backdrop blurs with mismatched radii or intervening draws.
- Never cap `ShaderParams` arbitrarily at 64 bytes if `HobelShaderUniforms` already supports 256 bytes (`[vec4<f32>; 16]`).
