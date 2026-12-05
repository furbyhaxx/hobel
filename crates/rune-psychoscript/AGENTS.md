# AGENTS.md — rune-psychoscript

Sandboxed pure-Rust JavaScript (PsychoScript) UI plugin runtime for Rune, with direct element builders, native Promises, async tasks, and hot reload (excluded from default workspace members; test with `-p rune-psychoscript`).

## Layout
- `src/vm.rs`, `src/script.rs`, `src/handle.rs`, `src/options.rs`, `src/require.rs`, `src/sources.rs`, `src/prelude.js`: sandboxed VM, CommonJS `require`, module loading.
- `src/ui/`, `src/bridge/`, `src/card.rs`, `src/scroll.rs`: JS -> Rune `El` builder bridge and host callbacks.
- `src/data.rs`, `src/functions.rs`, `src/task.rs`, `src/error.rs`: value marshalling, host functions, async task queue.
- `src/watch.rs`: file-watching hot reload (`watch` feature).

## Features
- `watch` (default), `serde`.

## Integration & invariants
- Dependencies: `rune`. Users: `examples/psychoscript-panel`, downstream plugin hosts.
- Pure Rust only (no C++ engine or WASI SDK); must compile on desktop, web, and mobile targets.
- Keep the sandbox strict: scripts can only reach capabilities explicitly exposed via host functions.
