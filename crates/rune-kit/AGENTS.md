# AGENTS.md — rune-kit

Generic, brand-free, themable UI component library above `rune`. Components read only semantic tokens from `Kit`; external theme crates (such as `themes/opencode`) supply the palette, typography, and glyphs.

## Layout
- `src/controls/`: buttons, text input, number field, color picker, checkboxes, switches, tabs, selects, etc.
- `src/containers/`, `src/overlays/`: layout containers, `Dialog`, popovers, sheets, menus.
- `src/markdown.rs`, `src/markdown/`, `src/mermaid.rs`, `src/math/`: Markdown renderer (`markdown`), Mermaid blocks (`mermaid`), math (`math`).
- `src/code_editor/`, `src/diff/`, `src/file_picker/`, `src/chart/`, `src/image_zoom/`: rich widgets.
- `src/scroll_bar/`, `src/list_nav.rs`, `src/line_selection.rs`, `src/feedback/`, `src/headless/`: shared widget utilities and headless test helpers.

## Features
- `syntax` (`rune-highlights`), `markdown`, `mermaid` (`rune-mermaid`), `math`, `frame-profile`.

## Integration & invariants
- Dependencies: `rune`, `rune-motion`, optional `rune-highlights`, `rune-mermaid`. Users: `themes/opencode`, examples, downstream apps.
- Never hardcode brand colours, brand fonts, or app-specific copy inside `rune-kit`; read tokens from `Kit` and labels from `rune::labels`.
- Respect `Cx::safe_area()` and `Cx::keyboard_inset()` in overlays and touch-friendly controls.
- Markdown nesting caps (`src/markdown/parser/builder.rs`) must stay safe on targets without `rune-taffy` stack continuation (`wasm32`, iOS, Android).
- Test with `cargo test -p rune-kit --features markdown,mermaid` (and check `--all-features` via `scripts/check-local.sh --features`).
