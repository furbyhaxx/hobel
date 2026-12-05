# AGENTS.md — rune-staging

Zero-Rune-dependency per-frame GPU upload staging pool and GPU health polling shared by Rune's renderers.

## Layout
- `src/buffer.rs`: reusable staging buffer ring/chunks avoiding per-frame `Queue::write_buffer`/`write_texture` allocations.
- `src/oversized.rs`: handling uploads larger than standard staging chunks.
- `src/health.rs`: GPU device health polling.

## Integration & invariants
- Dependencies: none in workspace (bottom layer). Users: `rune-gpu`, `rune-media`, `rune`, `rune-fx`, `rune-light`.
- Must keep steady-state frames allocation-free once staging chunks are warm; oversized uploads must not leak peak memory indefinitely.
