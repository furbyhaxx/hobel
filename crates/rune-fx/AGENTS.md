# AGENTS.md — rune-fx

Composable GPU special-effects passes (glow, pulses, electricity, fire, motion blur, distortion, shimmer, sparkles, aurora, grain) and procedural fills (liquid metal, mesh gradient, dither, grain gradient, fluted glass).

## Layout
- `src/renderer.rs`, `src/renderer_prepare.rs`, `src/pipes.rs`, `src/binds.rs`, `src/pack.rs`: GPU pipeline setup, bind groups, uniform packing, pass execution.
- `src/catalog.rs`, `src/params.rs`, `src/fill.rs`, `src/fill/`, `src/sim.rs`: effect catalog, parameter types, fill specs, simulation state.
- `src/cpu.rs`: CPU reference/fallback evaluation.
- `src/shaders/`: WGSL effect shaders.

## Integration & invariants
- Dependencies: `rune-motion`, `rune-staging` (sits beside `rune`; attached through `Compositor` / `El::effect`).
- Users: `crates/rune-ref` (differential verification), examples, downstream apps.
- Cross-update: changing packed uniform structs in `src/pack.rs` -> update matching WGSL layouts in `src/shaders/` and `src/cpu.rs`.
