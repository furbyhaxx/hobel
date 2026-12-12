---
document:
  type: "plan"
  id: "PLAN-0010"
  title: "Checked user-authored WGSL effects and grouped backdrop blur capture"
  description: "Upgrade El::shader with build-time WGSL validation, checked Rust-to-GPU uniform layouts, explicit filter reach for partial damage, and idle-stop; add BackdropGroup to coalesce sibling backdrop blur captures."
  status: "draft"
  revision: 7
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-12T15:04:02+01:00"
  created_by: "nukii"
  updated_by: "Hobel"
  changelog:
    - revision: 7
      reason: "Expose WGSL checks and harden capture boundaries"
      changes: ["Expose caller-side Naga validation", "Test shader clipping and GPU capture boundaries", "Record remaining occlusion work"]
---

# Checked user-authored WGSL effects and grouped backdrop blur capture

## Outcome

App and component authors can attach custom WGSL effects (`El::shader`) with compile-time/registration-checked Rust uniform structs, automatic clipping inheritance, accurate partial-damage expansion for neighborhood filters, and automatic idle-stop when offscreen or static. Sibling frosted surfaces (such as frosted list rows or toolbars) can opt into a shared `BackdropGroup` so Hobel captures and blurs the backdrop once instead of per element.

## Progress

- **Done** — Typed shader parameters, caller-side Naga validation with `check_shader!`, visibility-gated shader clocks and neighborhood filter reach. Changed offscreen sources conservatively draw the frame whole; Android and web use whole-frame fallback for neighborhood shaders. Compatible consecutive backdrop blurs can share a capture and pyramid through `El::backdrop_group`.
- **Now** — Extend shader-clock occlusion beyond a single opaque sibling over a root-level shader. Effects, native surfaces, nested shader layers and uncertain coverage keep the clock running; loop-only updates repaint so an animated cover can uncover a shader.
- **Later** — Slice 3: `hobel-ref` CPU fallback/diagnostics and WebGL2/Metal capability reporting.

## Current behavior and entry points

| Area | Current files |
|---|---|
| Element shaders | `crates/hobel/src/render/element_shader.rs`, `crates/hobel/src/render/element_shader_tests.rs`, `crates/hobel/src/render/shader_check.rs` |
| Damage & partial present | `crates/hobel/src/render/damaged.rs`, `crates/hobel/src/render/damaged_effect_tests.rs` |
| Backdrop blur & layers | `crates/hobel/src/render/backdrop_group.rs`, `crates/hobel/src/render/backdrop_blur.rs`, `crates/hobel/src/render/layers/encode.rs`, `crates/hobel/src/shaders/backdrop_blur.wgsl` |
| Compositor | `crates/hobel/src/compose.rs` |
| CPU reference oracle | `crates/hobel-ref/src/` |

Today `El::shader` accepts checked typed parameters and can declare neighborhood sampling reach. `ShaderSpec::uses_time` opts into the visibility-gated clock. `El::backdrop_group` lets compatible consecutive `El::backdrop_blur` records share a capture when their sampling footprints are safe and the union is economical.

## Slice 1 — Checked `ShaderParams`, filter reach, and idle-safe time

**Goal:** make `El::shader` safe, ergonomic, and partial-damage-correct across `wgpu`, native Metal, and WebGL2.

- [x] Add `ShaderParams` descriptors and registration-time Rust layout checks; validate descriptors against parsed Naga WGSL in tests.
- [x] Add a public build-time WGSL checker without a Naga runtime dependency.
- [x] Add `ShaderSpec::filter_reach(px: f32)` and `ShaderSpec::uses_time(bool)`; expand damage for neighborhood sampling and stop shader clocks when an element is not visible.
- [ ] Extend time-driven frame suppression beyond a single opaque covering sibling over a root-level shader.
- [x] Document and test premultiplied alpha, linear-vs-sRGB blend flag, and inherited rounded/continuous-corner clipping (`clip.wgsl`).

**Tests:**
- `crates/hobel/src/render/element_shader_tests.rs`: mismatched uniform field offset/type fails cleanly with diagnostic; valid struct passes.
- `crates/hobel/src/render/damaged_effect_tests.rs`: neighborhood shader expands dirty rect by `filter_reach`; offscreen `uses_time(true)` shader requests 0 frames.

**Done when:** custom WGSL effects validate their Rust uniform struct against Naga, never corrupt partial-damage edges, and never burn GPU frames when scrolled offscreen.

## Slice 2 — `BackdropGroup` shared backdrop capture

**Goal:** let related frosted elements share one backdrop capture (and one blur pyramid when blur radius/tint match) without breaking z-order or overlap correctness.

- [x] Add `El::backdrop_group(key: impl Into<String>)` following element-key conventions.
- [x] Group compatible consecutive backdrop blurs in `crates/hobel/src/render/backdrop_group.rs` and scope reuse to the active pass.
- [x] Reject a union when its area exceeds separate captures.
- [x] Reject groups where earlier blur output intersects a later sampling footprint, including linear-filter neighbors; intervening draws and native surfaces also prevent reuse.
- [x] Test ten grouped rows against separate captures using a test-only pyramid-encoding counter and GPU pixel comparison, including split draw ranges.

**Done when:** GPU counter tests confirm pass reduction, pixel diffs match ungrouped rendering within tolerance, and sparse/overlapping edge cases fall back safely.

## Slice 3 — Backend parity and `hobel-ref` diagnostics (sparse)

- Ensure precompiled/validated shader error reporting surfaces clearly on `metal-backend`, `wgpu`, and `webgl` (reporting unsupported features cleanly instead of panicking).
- Add a deterministic placeholder/warning mode in `hobel-ref` so CPU golden tests remain explicit about custom GPU shader regions.

## What not to do

- Never break the fast path of Hobel's 128-byte uber-quad pipeline for elements that do not use custom shaders.
- Never silently batch overlapping backdrop blurs with mismatched radii or intervening draws.
- Never cap `ShaderParams` arbitrarily at 64 bytes if `HobelShaderUniforms` already supports 256 bytes (`[vec4<f32>; 16]`).
