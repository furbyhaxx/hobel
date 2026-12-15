# AGENTS.md — hobel-islands

Pure-Rust Islands design-system crate above `hobel` and `hobel-kit` (`default-features = false`): floating islands on a frame canvas (JetBrains Islands Dark, Deep Navy, Cool Slate), 4-group IDE tool stripes, editor tabs with hover maximise/restore, flush bottom permission/questionnaire docks, and one-thumb mobile navigation drawer + long-press reorderable tool dock.

- `#![forbid(unsafe_code)]`; zero product-specific domain types; compiles cleanly on native, mobile, and `wasm32-unknown-unknown`.
- `src/theme.rs`, `src/theme_scope.rs`: `IslandsTheme` (`Copy + Eq + Hash`), `IslandsPalette`, `IslandsDensity`, `SidebarSurface`, and `IslandsScope` (always yielding to `SystemContrast` forced-colors).
- `src/motion.rs`: `IslandsTransition` collapsing to `Transition::none()` / `Spring::NONE` under `is_reduced_motion() || forced_colors`.
- `src/icons.rs`, `build.rs`: sorted static icon lookup (`binary_search`).
- `src/controls.rs`, `src/toolbar.rs`, `src/status_bar.rs`, `src/dock_card.rs`: outlined controls, main toolbar (`ChromeInsets`-aware), 24 pt status bar, and flush bottom permission/questionnaire dock skins.
- `src/shell.rs`, `src/tool_stripe.rs`, `src/island.rs`, `src/editor_tabs.rs`: desktop frame/island canvas, 4-group tool stripes, island headers, and editor tabs over `hobel_kit::shell` docking primitives.
- `src/mobile/`: `52 pt` phone app bar, `100vw - 20 pt` navigation drawer skin, `56 pt` tool dock skin, slim composer box, mobile questionnaire dock, and `14 pt`-radius bottom sheets.
- Change public `hobel-islands` APIs -> update `.agents/skills/hobel-islands/` (and `.agents/skills/hobel/` index) and run `python3 scripts/check_skills.py .`.
