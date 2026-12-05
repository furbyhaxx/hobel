# AGENTS.md — rune-cli

Cross-platform CLI (`rune`) for scaffolding (`new`), checking (`check`), diagnosing (`doctor`), and running Rune apps with guarded hot reload (`dev`).

## Layout
- `src/main.rs`, `src/lib.rs`, `src/args.rs`: CLI entry and argument parser (`New`, `Dev`, `Check`, `Doctor`).
- `src/dev/`: `rune dev` runner (`auto`, `hot`, `restart` modes), process-group lifecycle, rebuild loop.
- `src/new.rs`, `src/pins.rs`, `src/git_rev.rs`, `src/config.rs`: project scaffolding and Rune rev pin verification.
- `src/watch.rs`, `src/guard.rs`, `src/glob.rs`, `src/doctor.rs`, `src/dx.rs`: file watcher, hot-reload safety guards, toolchain diagnostics.

## Invariants
- Workspace lint enforces `deny(unsafe_code)`; keep `unsafe` isolated to leaf OS process-group code only.
- `rune check` / `pins.rs` verifies every `rune-framework` dependency and `[patch.crates-io]` pin matches a single rev; keep aligned with `AGENTS.md` vendor rules.
