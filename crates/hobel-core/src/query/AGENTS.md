# AGENTS.md — query

- `cache.rs` owns the clock-fed reducer: LRU, byte accounting, refresh deadlines, tags, and cooperative cancellation. `cache_tests.rs` drives events with a virtual millisecond clock.
- `hobel::query` owns transaction time conversion and task dispatch. Keep the reducer free of I/O and use `machine::Attempt` to fence completions independently of worker cancellation.
- Count retained stale data against the byte limit. Remove deadline and eviction metadata when entries leave the cache.
