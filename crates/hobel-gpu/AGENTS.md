# AGENTS.md — hobel-gpu

GPU adapter selection, backend dispatch, device error/health logging, analytic GPU springs, and Hobel's native Apple Metal backend.

## Layout
- `src/backend.rs`, `src/pick.rs`, `src/configure.rs`, `src/fallback.rs`, `src/lazy_init.rs`: adapter selection, surface configuration, fallback (WARP/GLES/Vulkan), lazy init.
- `src/metal/`: native `objc2-metal` backend (`metal-backend` feature, default on) wired via `wgpu::custom`.
- `src/springs.rs`, `src/shaders/springs.wgsl`: analytic GPU spring tracks.
- `src/dx12_compiler.rs`, `src/d3d11_interop.rs`, `src/shared_texture.rs`: Windows DX12/D3D11 interop and zero-copy textures.
- `src/health.rs`, `src/memory.rs`, `src/indirect.rs`: GPU health monitoring, memory budgets, indirect draw support.

## Features
- `metal-backend` (default), `test-gpu-counters`.

## Integration & invariants
- Dependencies: `hobel-core`, `hobel-motion`, `hobel-staging`. Users: `crates/hobel`, `crates/hobel-media`.
- macOS defaults to `metal-backend`; iOS defaults to `wgpu` unless `GpuBackend::Metal` is chosen; Android/Linux/Windows/web use `wgpu`.
- `vendor/wgpu-hal` and `vendor/naga` patches affect backend behavior here; check `vendor/AGENTS.md` before working around driver bugs.
- Cross-update: changing `metal/` or `pick.rs` -> verify both `metal-backend` and `--no-default-features` (`wgpu`) paths compile, and check `cargo check-wasm` + Android targets.
