# AGENTS.md — hobel-icons

Curated general-purpose Lucide SVG icon catalog (`pub static` `hobel_text::Icon` constants) for Hobel apps and `hobel-kit` components.

## Layout
- `src/lib.rs`: `#![forbid(unsafe_code)]`, flat sorted re-exports of every icon constant, `ALL` slice, and `#[cfg(test)] mod tests;`.
- `src/nav.rs`: navigation, directional arrows/chevrons, shell panels, and window controls.
- `src/media.rs`: audio/video playback, volume, cast/output devices, books, and bookmarks.
- `src/editor.rs`: notes, rich-text formatting, lists, clipboard, search, and sort/filter actions.
- `src/files.rs`: folders, files, cloud sync, connectivity, storage, and sharing.
- `src/system.rs`: settings, accounts, security, visibility, notifications, devices, status, and input hardware.
- `src/tests.rs`: exhaustive metadata and `hobel_text::icon::icon_coverage` rasterization checks across `ALL`.

## Integration & invariants
- Dependencies: `hobel-text` (`default-features = false`) only; never pull `hobel`, `hobel-kit`, fonts, or GPU crates.
- Pure-Rust, `#![forbid(unsafe_code)]`, `wasm32`-clean.
- Keep every `.rs` file well under 800 non-test lines; keep `src/lib.rs` `mod` and `pub use` lists sorted one item per line.
- Every icon uses Lucide's 24×24 viewBox (`view: 24.0`) wrapped in `<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">…</g>` and must be listed in `ALL`.
- Attribution lives in root `THIRD_PARTY_NOTICES.md` (Lucide Icons ISC License + Feather MIT License for derived icons).
