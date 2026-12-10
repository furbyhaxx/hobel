# AGENTS.md — hobel-register

Zero-Hobel-dependency distributed registration macro (`slice!`, `Part`) built on `linkme` so modules register stories, scenes, or knob groups locally without editing a central list.

## Layout
- `src/lib.rs`: `Part` trait/struct and `slice!` macro.
- `src/tests.rs`: registration order and macro hygiene tests.

## Integration & invariants
- Dependencies: none in workspace (`linkme` only). Users: examples and downstream apps.
- Must work cleanly across macOS, Windows, Linux, iOS, Android, and `wasm32` linkers (don't assume ELF-only linker sections).
