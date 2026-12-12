Desktop debug/tooling inspector. `runtime.rs` registers this module. Each `HostState` owns its server.
- Keep socket I/O on the worker. Read-only queries use `WakeEvent::Inspect` without requesting redraw.
- Keep snapshots and frame summaries shared with `tooling/trace.rs`. Protocol changes also update `crates/hobel-cli/src/inspect.rs` and both inspector test files.
