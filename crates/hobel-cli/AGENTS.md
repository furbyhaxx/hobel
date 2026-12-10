# AGENTS.md — hobel-cli

Cross-platform CLI (`hobel`) for scaffolding (`new`), checking (`check`), diagnosing (`doctor`), and running Hobel apps with guarded hot reload (`dev`).

## Layout
- `src/main.rs`, `src/lib.rs`, `src/args.rs`: CLI entry and argument parser.
- `src/dev/`: `hobel dev` runner (`auto`, `hot`, `restart` modes), process-group lifecycle, rebuild loop.
- `src/new.rs`, `src/pins.rs`, `src/git_rev.rs`, `src/config.rs`: project scaffolding and Hobel rev pin verification.
- `src/watch.rs`, `src/guard.rs`, `src/glob.rs`, `src/doctor.rs`, `src/dx.rs`: file watcher, hot-reload safety guards, toolchain diagnostics.
- `src/android.rs`: embeds `scripts/android_app.py` and its ELF checker and manifest so installed binaries can package apps outside a Hobel checkout. Keep packaging option parsing and Android doctor probes in that shared driver.

## Invariants
- Workspace lint enforces `deny(unsafe_code)`; keep `unsafe` isolated to leaf OS process-group code only.
- `hobel check` / `pins.rs` verifies every `hobel-framework` dependency and `[patch.crates-io]` pin matches a single rev; keep aligned with `AGENTS.md` vendor rules.
