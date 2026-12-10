# AGENTS.md — hobel-highlights

Zero-Hobel-dependency build-time-translated code highlighter (80 languages) derived from `@pierre/highlights` WebAssembly into pure Rust with no JS/WASM runtime at execution time.

## Layout
- `src/lib.rs`: public highlighting API.
- `src/langs.rs`: supported language registry.
- `src/rt.rs`, `src/env.rs`: minimal translated runtime/environment glue.

## Integration & invariants
- Dependencies: none in workspace. Users: `crates/hobel-kit` (`syntax` feature).
- Output tokens must remain compatible with `@pierre/highlights` / OpenCode syntax themes.
- Keep `src/rt.rs` and `src/langs.rs` allocation-light and free of runtime Wasm engines.
