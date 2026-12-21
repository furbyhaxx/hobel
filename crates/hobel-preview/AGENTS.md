# AGENTS.md — hobel-preview

Reusable GPU preview player and host-owned stateful widget catalog for `hobel-script` across `hobel-kit`, `hobel-theme-opencode`, `hobel-fluent`, `hobel-islands`, Markdown/Mermaid/Charts, and custom app widgets (excluded from default workspace members; test with `-p hobel-preview`).

## Layout
- `src/lib.rs`: public API (`PreviewApp`, `PreviewConfig`, `PreviewRegistry`, `WidgetStore`, `HasWidgetStore`) and `wasm32` entry points (`start`, `hobel_preview_reload`, `hobel_preview_catalog`).
- `src/theme.rs`: built-in (`kit`, `opencode`, `fluent`, `islands`, `islands-navy`, `islands-slate`) and custom theme resolution + semantic `@hobel/ui` palette.
- `src/store.rs`: host-owned `WidgetStore` (`TextEdit`, disclosure, slider, rating state surviving `Script::reload`).
- `src/catalog.rs`: machine-readable JSON catalog (`--catalog`).
- `src/widgets/`: theme-adaptive inputs (`inputs.rs`), display/data controls (`display.rs`), Markdown/Mermaid/charts (`rich.rs`), explicit Fluent (`fluent.rs`), explicit Islands (`islands.rs`), and custom widget registration (`mod.rs`).
- `src/app.rs`, `src/web_bridge.rs`, `src/main.rs`: preview chrome (Desktop/Phone/Split viewports, theme & dark toggles), `@hobel/preview` JS module (`submit`, `draft`, `fieldValue`, `setFieldValue`, `notify`), SSE reload bridge, and native CLI runner.

## Integration & invariants
- `#![forbid(unsafe_code)]`; compiles cleanly on native desktop and `wasm32-unknown-unknown`.
- Keep all stateful widgets (`textInput`, `textArea`, `searchBox`, `select`, `accordion`, `slider`, `rating`) backed by `WidgetStore` outside the JS VM and require explicit non-empty `key` props so live reloads never lose user input.
- Update `src/catalog.rs` whenever adding or changing built-in widgets or themes.
