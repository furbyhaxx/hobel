# AGENTS.md — hobel-cli

Verb-first CLI and Cargo subcommand (`hobel` and `cargo-hobel`) driven by `Hobel.toml` and `cargo metadata`.

## Layout
- `src/main.rs`, `src/bin/cargo_hobel.rs`, `src/lib.rs`: binary entry points and top-level command dispatch.
- `src/args/{mod,parse,help}.rs`: argument types, per-command flag parsers, and `--help` topics.
- `src/cargo_meta.rs`: `cargo metadata --no-deps` workspace/package/target discovery.
- `src/config/{mod,parse}.rs`, `src/config_tests.rs`: strict `Hobel.toml` parser, flavor merging, and `ResolvedRunConfig` / `ResolvedAppIdentity`.
- `src/dev/`: `hobel run` dispatcher (`desktop` hot/restart, `web`, `android`, `ios`), `dx` hot-patching loop, process-group lifecycle, compiler mirror.
- `src/build_cmd.rs`, `src/ops.rs`: `hobel build <desktop|web|apk|aab|macos|ios|ipa>`, `install`, `logs`, `test`, `clean`, `screenshot`.
- `src/review/`: `hobel review` scene matrix, lint rules, contact sheets and reports.
- `src/web.rs`, `src/web_server.rs`, `src/wasm_bindgen.rs`: pure-Rust `wasm32` builder, `Cargo.lock`-aware `wasm-bindgen` auto-cache/resolver, and built-in localhost HTTP server with COOP/COEP headers and live reload.
- `src/preview/{mod,server}.rs`, `src/args/preview.rs`: `hobel preview` zero-recompile GPU preview server (cached WASM player, SSE reload, `--widgets`, `--player`, `answers.jsonl`).
- `src/android.rs`, `src/apple.rs`: embedded `scripts/android_app.py`, `scripts/mac_app_{bundle,install}.py`, and `scripts/ios-app` drivers so installed binaries work outside a Hobel checkout.
- `src/devices.rs`, `src/completions.rs`: `hobel devices`, `hobel emulators`, and `hobel completions <bash|zsh|fish|powershell>`.
- `src/new.rs`, `src/pins.rs`, `src/git_rev.rs`, `src/doctor.rs`, `src/audit.rs`, `src/guard.rs`, `src/watch.rs`, `src/dx.rs`: project scaffolding (`create`), pin verification (`check`), toolchain diagnostics (`doctor`), static performance audit, AST hot-reload guard.

## Invariants & cross-updates
- Workspace lint enforces `deny(unsafe_code)`; keep `unsafe` isolated to leaf OS process-group code in `src/dev/proc.rs`.
- `Hobel.toml` (capital `H`) is the only config file; reject unknown keys and lowercase `hobel.toml` with actionable messages.
- Change CLI commands or flags in `src/args/` -> update `src/args/help.rs`, `src/completions.rs`, `README.md`, and `.agents/skills/hobel/references/setup-and-cli.md`.
- Change `Hobel.toml` schema -> update `src/config/parse.rs`, `src/config_tests.rs`, `src/new.rs`, `README.md`, and `.agents/skills/hobel/references/setup-and-cli.md` (verified by `python3 scripts/check_skills.py .`).
- Keep `src/pins.rs` aligned with root `Cargo.toml` `[patch.crates-io]` vendor rules and `.agents/skills/hobel/references/setup-and-cli.md`.
