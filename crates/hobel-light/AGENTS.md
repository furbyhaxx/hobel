# AGENTS.md — hobel-light

Real-time 2D SDF lighting and glass renderer over Hobel's analytic rounded-rect primitives: soft shadows, bevel normals, god rays, and radiance-cascade GI.

## Layout
- `src/gpu.rs`, `src/render.rs`, `src/targets.rs`, `src/glass.rs`, `src/timing.rs`: GPU passes, render targets, glass refraction, pass timing.
- `src/cpu.rs`: CPU reference math.
- `src/shaders/`: WGSL lighting shaders.
- `src/abi_tests.rs`: Rust <-> WGSL struct layout checks.

## Features
- `test-gpu-counters`.

## Integration & invariants
- Dependencies: `hobel-staging` (sits beside `hobel`; attached through `Compositor`).
- Cross-update: changing any GPU uniform/primitive struct -> keep `src/abi_tests.rs` and `src/shaders/` layouts in lockstep.
