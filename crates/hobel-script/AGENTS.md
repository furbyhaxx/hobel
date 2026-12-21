# AGENTS.md — hobel-script

Sandboxed pure-Rust JS/TS/JSX/TSX UI scripting runtime for Hobel, with direct element builders, native Promises, async tasks, precompiled `.psbc` bytecode, and hot reload (excluded from default workspace members; test with `-p hobel-script`).

## Layout
- `src/vm.rs`, `src/script.rs`, `src/lifecycle.rs`, `src/handle.rs`, `src/options.rs`, `src/require.rs`, `src/sources.rs`, `src/sources/`, `src/prelude.js`: sandboxed VM, CommonJS/ESM `require`, module loading, and `.psbc` precompilation.
- `src/transform/`: in-process JS/TS/JSX/TSX compiler and static JSX prop hoisting (`compiler` feature, `oxc_*`).
- `src/ui/`, `src/bridge/`, `src/card.rs`, `src/scroll.rs`, `src/absent.rs`: JS/JSX -> Hobel `El` builder bridge and host callbacks.
- `src/data.rs`, `src/functions.rs`, `src/functions/`, `src/signal.rs`, `src/task.rs`, `src/workers/`, `src/error.rs`: value marshalling, host functions, signals, async task queue.
- `src/watch.rs`: debounced file-watching hot reload (`watch` feature, `notify`).

## Features
- `runtime` (default), `compiler` (default), `watch`, `serde`.

## Integration & invariants
- Dependencies: `hobel`, `hobel-core`, internal `psychoscript` VM (private detail; never expose as public Hobel branding). Users: `examples/script-panel`, downstream plugin and preview hosts.
- Pure Rust only (no C++ engine or WASI SDK); must compile on desktop, web, and mobile targets.
- Keep the sandbox strict: scripts can only reach capabilities explicitly exposed via host functions.
- Keep committed `src/prelude.psbc`, `src/prelude_stripped.psbc`, and `src/no_compiler_smoke_init.psbc` byte-identical to `src/prelude.js` / `NO_COMPILER_SMOKE_INIT` (verified by `prelude_tests.rs`).
