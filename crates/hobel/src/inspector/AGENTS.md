Debug/tooling inspector. `runtime.rs` registers this module. Desktop and iOS hosts keep the server in `HostState`; Android owns one server for its page stack and routes commands to the top page.
- Keep socket I/O on the worker. Use `WakeEvent::Inspect` on desktop and the inspector-only host wake on mobile; schedule a frame only when `inspect_request` reports that the view needs a redraw.
- Desktop Unix sockets use filesystem permissions. TCP binds only to `127.0.0.1` and requires a valid per-session token before parsing JSON. Never log tokens.
- Keep snapshots and frame summaries shared with `tooling/trace.rs`. Protocol changes also update `crates/hobel-cli/src/inspect.rs` and both inspector test files.
