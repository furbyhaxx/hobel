# AGENTS.md — rune-ref

Scalar CPU reference renderer (oracle) for Rune's 128-byte device-pixel `Instance` stream and differential GPU test runner (excluded from default workspace members; test with `-p rune-ref`).

## Layout
- `src/shader.rs`, `src/blend.rs`, `src/layer.rs`: strict Rust `f32` scalar evaluation (no `mul_add` or fast-math; pinned `libm` transcendentals) producing canonical sRGB RGBA8.
- `src/generate.rs`, `src/main.rs`: reference frame generator CLI.
- `src/gpu.rs`, `src/gpu_tests.rs`: differential comparison against the live GPU renderer (`gpu` feature).

## Features
- `gpu` (enables live GPU differential tests).

## Integration & invariants
- Dependencies: `rune`, `rune-fx`.
- Serves as the ground-truth oracle for `crates/rune/src/shaders/` and `crates/rune-fx/src/shaders/`.
- Don't change scalar math to chase a GPU driver quirk; fix the shader or document the tolerance explicitly in `src/gpu_tests.rs`.
