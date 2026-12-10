# AGENTS.md — hobel-knobs

Live tuning values organized in groups tied to keyed elements, plus the optional Cmd+Shift+K tuning overlay/side panel.

## Layout
- `src/lib.rs`, `src/tree.rs`: knob registration, group tree, value storage.
- `src/view.rs`, `src/rows.rs`, `src/side.rs`, `src/side_list.rs`, `src/style.rs`, `src/icons.rs`: tuning panel and side-panel UI (`panel` feature).

## Features
- `panel` (enables the live UI panel; when off, knob reads stay zero-overhead defaults).

## Integration & invariants
- Dependencies: `hobel`. Users: examples and downstream apps (typically behind an optional app `knobs` feature).
- Keep default (no-`panel`) builds compiling cleanly with minimal overhead so release apps pay nothing when tuning UI is disabled.
