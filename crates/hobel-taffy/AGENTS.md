# AGENTS.md — hobel-taffy

Zero-Hobel-dependency compact retained layout store (`CompactStyle`, `LayoutStore`) driving Taffy's Flexbox, Grid, and Block solvers directly.

## Layout
- `src/store.rs`, `src/style/`, `src/cache.rs`, `src/view.rs`, `src/aspect.rs`: compact style storage, retained node store, layout cache, aspect ratio.
- `src/stack.rs`: stack continuation for deep flex nesting on desktop targets.
- `src/baseline_store.rs`: baseline Taffy comparison store (`baseline-taffy` feature).

## Features
- `baseline-taffy` (optional, for differential benchmarks/tests).

## Integration & invariants
- Dependencies: none in workspace (bottom layer). Users: `crates/hobel`.
- Stack continuation in `src/stack.rs` does not apply on `wasm32`, iOS, or Android; keep deep-nesting limits in `hobel-kit` markdown aligned with targets without continuation.
- Layout changes should stay zero-allocation in steady frames and preserve differential parity against `baseline-taffy`.
