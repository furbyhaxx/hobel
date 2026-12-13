# AGENTS.md — hobel-kit

Generic, brand-free, themable UI component library above `hobel`. Components read only semantic tokens from `Kit`; external theme crates (such as `themes/opencode`) supply the palette, typography, and glyphs.

## Layout
- `src/controls/`: buttons, text input, number field, color picker, checkboxes, switches, tabs, selects, etc.
- `src/overlays/toast/queue.rs` shares the toast stack's expiry logic and consumes actions before dispatch. Call its poll from the deadline-owning window.
- `src/commands.rs` owns shared commands, state and shortcut dispatch. `src/headless/menu_bar.rs` uses Kit menus for top-level and nested keyboard navigation.
- `src/containers/`, `src/overlays/`: layout containers, `Dialog`, popovers, sheets, menus.
- `src/markdown.rs`, `src/markdown/`, `src/mermaid.rs`, `src/math/`: Markdown renderer (`markdown`), Mermaid blocks (`mermaid`), math (`math`).
- `src/code_editor/`, `src/diff/`, `src/file_picker/`, `src/chart/`, `src/image_zoom/`: rich widgets.
- `src/scroll_bar/`, `src/list_nav.rs`, `src/line_selection.rs`, `src/feedback/`, `src/headless/`: shared widget utilities and headless test helpers.

## Features
- `syntax` (`hobel-highlights`), `markdown`, `mermaid` (`hobel-mermaid`), `math`, `frame-profile`.

## Integration & invariants
- Dependencies: `hobel`, `hobel-motion`, optional `hobel-highlights`, `hobel-mermaid`. Users: `themes/opencode`, examples, downstream apps.
- Use `Tree::cascade_checks` for model-owned branch checks with a separate chevron action.
- Use `FieldBinding` and editor `build_with` methods when a downstream crate supplies field chrome and visible labels.
- Use `TimePickerState` to keep time picker drafts separate from the accepted `TimeFieldState`. `ColorFields` pairs with `ColorPickerState` to synchronize preview, hex and channel editors.
- Call `CommandSet::handle_shortcut` once from the owning window's key handler.
- Use `headless::AccordionState` for keyed single-open or multi-open panel state and `headless::Disclosure` for header and panel associations.
- Use `Avatar` for grapheme-safe initials and image fallback. Skins can supply forced-color glyph and surface colors.
- Connect `headless::CarouselState::poll` to the window clock when slides can rotate. Manual navigation pauses rotation.
- Use `Skeleton` for placeholder geometry. Put loading status and busy state on the containing region.
- Use `headless::Rating` for score bounds, pointer preview, keyboard input and the committed accessibility value.
- Never hardcode brand colours, brand fonts, or app-specific copy inside `hobel-kit`; read tokens from `Kit` and labels from `hobel::labels`.
- `headless::Drawer` handles inline and modal side panel layout. Use `headless::Popover::mount_at` to anchor to an existing control.
- Respect `Cx::safe_area()` and `Cx::keyboard_inset()` in overlays and touch-friendly controls.
- Markdown nesting caps (`src/markdown/parser/builder.rs`) must stay safe on targets without `hobel-taffy` stack continuation (`wasm32`, iOS, Android).
- Test with `cargo test -p hobel-kit --features markdown,mermaid` (and check `--all-features` via `scripts/check-local.sh --features`).
- Change public components, builders, or mobile widgets -> update `.agents/skills/hobel/` (and `.agents/skills/hobel-mobile/` for `src/mobile/`) and run `python3 scripts/check_skills.py .`.
