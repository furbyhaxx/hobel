# AGENTS.md — hobel-perf

Bounded local performance diagnostic recorder for native Hobel apps.

## Layout
- `src/recorder.rs`, `src/recorder/`: rolling capture hooks and session lifecycle.
- `src/store.rs`, `src/store/`: bounded on-disk storage with single open handle.
- `src/incident.rs`, `src/stats.rs`: incident snapshots and summary statistics.

## Integration & invariants
- Dependencies: `procwatch` (sits beside `hobel`).
- Apps explicitly pick the output directory and install hooks; never install a global allocator, open network sockets, trigger UI redraws, or format strings per frame.
- Keep one open handle and write summaries only on incidents or shutdown — never rewrite files on a background timer while idle.
