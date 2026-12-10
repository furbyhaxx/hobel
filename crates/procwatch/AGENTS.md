# AGENTS.md — procwatch

In-process memory/CPU telemetry (`libc` only; zero Hobel dependencies): physical footprint, per-thread CPU, open FD counts, counting allocator, byte gauges for native buffers, log warnings, and loopback JSON endpoint.

## Layout
- `src/lib.rs`: snapshot API, log warnings, loopback server.
- `src/alloc.rs`, `src/alloc/`: counting global allocator (`alloc-sites` feature records allocation sites).
- `src/gauge.rs`: byte gauges for off-heap/GPU/native buffers (`release-gauges` enables gauges in release builds).

## Integration & invariants
- Users: `crates/hobel` (optional) and `crates/hobel-perf`.
- Never depend on any `hobel-*` crate or heavy third-party crate; keep `libc`-only minimalism.
- Counting allocator paths must never allocate recursively or lock in ways that deadlock inside `alloc`/`dealloc`.
- Cross-update: adding a public metric or JSON field -> update `crates/hobel-perf` consumers and `src/tests.rs`.
