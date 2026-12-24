# AGENTS.md — hobel-preview

Embeddable live preview surfaces, the `hobel preview` player, and the host-owned stateful widget catalog for `hobel-script` across `hobel-kit`, `hobel-theme-opencode`, `hobel-fluent`, `hobel-islands`, Markdown/Mermaid/Charts, and custom app widgets (excluded from default workspace members; test with `-p hobel-preview`).

## Layout
- `src/lib.rs`: public API re-exports and the built-in player's `wasm32` `start` (feature `player-entry`).
- `src/snapshot.rs` and `src/contrast.rs`: native capture and contrast from three inspection paints of the settled frame. Keep checks independent of tree serialization. Exercise both modes with `cargo test -p hobel-cli -p hobel-preview --lib --test preview snapshot`.
- `src/surface/`: `PreviewSurface<S>` (`preview_surface.rs`: VM, store, theme, viewport, key namespace, bundle apply), `Viewport` (`viewport.rs`), `PreviewHost`/`HostReply` (`host.rs`), `SurfaceError` (`error.rs`); tests in `surface_tests.rs` drive a two-surface host app.
- `src/bundle.rs`: `BundlePayload`, `BundleConfig`, `BUNDLE_FORMAT` and bundle -> `Sources`.
- `src/js_api.rs`: the `@hobel/preview` module (`submit`, `draft`, `notify`, `state`, `fieldValue`, `setFieldValue`, `theme`, `viewport`, `dark`, `device`), the only host module a surface registers.
- `src/theme.rs`: built-in (`kit`, `opencode`, `fluent`, `islands`, `islands-navy`, `islands-slate`) and custom theme resolution + semantic `@hobel/ui` palette.
- `src/store.rs`: `WidgetStore`, a shared handle per surface (`TextEdit` cells bound with `El::on_edit_shared`, disclosure, slider, rating state surviving `Script::reload`).
- `src/catalog.rs`: machine-readable JSON catalog (`--catalog`).
- `src/widgets/`: theme-adaptive inputs (`inputs.rs`), display/data controls (`display.rs`), Markdown/Mermaid/charts (`rich.rs`), explicit Fluent (`fluent.rs`), explicit Islands (`islands.rs`), and custom widget registration (`mod.rs`).
- `src/player/` (feature `player`): `app.rs` (`PreviewApp`, `PreviewState`: one surface in Desktop/Phone/Split chrome with theme and dark toggles), `host.rs` (answers to the dev server, a JSONL file, or a sink), `web_bridge.rs` (`wasm32` bundle fetch, SSE reload, singleton handle); `src/main.rs` is the desktop binary; player tests in `src/tests.rs`.

## Integration & invariants
- `#![forbid(unsafe_code)]`; compiles cleanly on native desktop and `wasm32-unknown-unknown`.
- Widget handlers take the host's `S` only to satisfy the element API and act on the surface's own store and script; never require a trait on `S`.
- Library users build without features; test with `cargo test -p hobel-preview --features player`.
- Keep all stateful widgets (`textInput`, `textArea`, `searchBox`, `select`, `accordion`, `slider`, `rating`) backed by `WidgetStore` outside the JS VM and require explicit non-empty `key` props so live reloads never lose user input.
- Update `src/catalog.rs` whenever adding or changing built-in widgets or themes.
