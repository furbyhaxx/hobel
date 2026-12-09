# AGENTS.md — rune-fluent

Fluent 2-inspired app components above `rune` and `rune-kit`. Depends on Rune Kit's headless behavior with kit default features off.

- `src/theme.rs`: semantic light, dark, and system contrast colors and typography.
- `src/button.rs`: action appearance using the shared headless button.
- `src/title_bar.rs`: app title and slots using Rune's titlebar geometry and input. Host caption controls and platform hit testing stay in `rune`.
- `src/navigation.rs`, `src/panel.rs`, `src/search_box.rs`, `src/switch.rs`: reusable shell, input and settings pieces.
- `examples/gallery/`: Field Notes showcase and named headless scenes. Check with `cargo check -p rune-fluent --all-targets` and `cargo test -p rune-fluent`.
