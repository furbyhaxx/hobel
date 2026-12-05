# AGENTS.md — rune-core

Zero-GPU, zero-windowing foundation primitives shared across the entire stack.

## Layout
- Visual/design primitives: `color.rs`, `gradient.rs`, `shape.rs`, `shape/`, `tokens.rs`, `theme.rs`, `env.rs`.
- State & concurrency: `machine.rs` + `machine/` (`State`/`Event`/`Effects`/`Attempt`/`Seq`), `live.rs` + `live/`, `latest.rs` + `latest/`, `task.rs`, `tracked.rs`, `growth.rs` + `growth/`, `main_queue.rs` (Apple `dispatch_after_f`).
- Diagnostics & storage: `marks.rs`, `dirs.rs` (`AppDirs`, `RUNE_DIRS_ROOT`), `prefs.rs` + `prefs/`, `cold.rs`.

## Integration & invariants
- Dependencies: `rune-motion` only. Never depend on `wgpu`, `winit`, `rune-text`, or `rune`.
- Users: every core crate (`rune-gpu`, `rune-image`, `rune-text`, `rune-edit`, `rune-spell`, `rune-media`, `rune`).
- Keep `wasm32` compatible: no unconditional `std::fs` / `std::thread` calls on web.
- `dirs.rs`: `RUNE_DIRS_ROOT` must always take precedence over platform defaults; never create directories on disk when resolving paths.
- Don't add public fields to struct-literal types re-exported by `rune` (`Env`, `PaletteSeed`, etc.); add builder methods.
