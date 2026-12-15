---
name: "hobel-islands"
description: "Build desktop, web, and mobile workbench apps in JetBrains Islands style using crates/hobel-islands on top of hobel and hobel-kit: IslandsTheme (JetBrainsDark, DeepNavy, CoolSlate), IslandsScope with SystemContrast forced-colors support, IslandsTransition, MainToolbar, StatusBar, ToolStripe (4-group IDE dock stripes), IslandsShell, IslandHeader, EditorTabs with maximise/restore, flush PermissionDock and QuestionnaireDock cards, and one-thumb mobile PhoneAppBar, IslandsDrawer, IslandsToolDock, ComposerBox, and bottom sheets. Use on top of the hobel skill whenever building or styling a hobel-islands app or Islands workbench UI."
license: "MIT"
compatibility: "OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, GitHub Copilot"
metadata:
  version: "1.0.0"
  created: "2026-12-15T14:30:00+01:00"
  updated: "2026-12-15T14:30:00+01:00"
  verified: "2026-12-15"
  owner: "hobel"
  delete-when: "hobel-islands APIs materially change without refreshing this skill."
  keywords: "hobel,hobel-islands,islands,jetbrains,workbench,ide,docking,tool-stripe,editor-tabs,questionnaire,mobile-drawer,forced-colors"
---

# Hobel Islands (Desktop, Web, and Mobile Workbenches)

General Hobel state, layout, performance, and verification rules live in the `hobel` skill. Load this skill on top of `hobel` when building or styling Islands-style workbenches with `crates/hobel-islands`.

## Workflow

1. **Depend on `hobel-islands` at the exact same Hobel `rev`** as `hobel` and `hobel-kit` (`hobel-islands` sets `#![forbid(unsafe_code)]`, disables `hobel-kit` default features, and compiles on desktop, mobile, and `wasm32-unknown-unknown`).
2. **Resolve the window theme and honor system preferences:**
   - Call `let theme = IslandsTheme::for_window(cx);` or `IslandsTheme::from_context(cx)` with `IslandsPalette::{JetBrainsDark, DeepNavy, CoolSlate}`, `IslandsDensity::{Comfortable, Compact}`, and `SidebarSurface::{Island, OnFrame}`.
   - Wrap subtrees with `IslandsScope` to propagate palette, density, or sidebar-surface overrides while always yielding to `SystemContrast` forced-colors.
   - Use `theme.kit()` to apply matching `hobel-kit` semantic tokens and component part overrides (outlined inputs, popups, tabs, buttons, and scrollbars).
3. **Compose desktop and mobile workbench surfaces:**
   - Desktop: combine `MainToolbar` (`44 pt`, `ChromeInsets`-aware), `IslandsShell` / `IslandsWorkspace` (`10 pt` floating islands on `surface.frame` with `8 pt` gaps), `ToolStripe` (`48 pt` icon / `80 pt` labeled 4-group dock stripes over `hobel_kit::shell::ToolStripeModel`), `IslandHeader` (`40 pt`), `EditorTabs` (hover maximise/restore, 5-zone split drop preview over `hobel_kit::shell::DockingModel`), `StatusBar` (`24 pt`), and flush bottom `PermissionDock` / `QuestionnaireDock` cards (`<= 55%` pane height cap over `hobel_kit::headless::questionnaire::DockQueue`).
   - Mobile (`hobel_islands::mobile`): combine `PhoneAppBar` (`52 pt`), `IslandsDrawer` (`100vw - 20 pt` full-height drawer over `hobel_kit::mobile::NavigationDrawer`), `IslandsToolDock` (`56 pt` + safe-area long-press reorderable dock over `hobel_kit::mobile::ToolDock`), `ComposerBox`, `MobileQuestionnaireDock` (`<= 70%` viewport height cap), and `14 pt`-radius bottom sheets.
4. **Apply motion and icons safely:**
   - Use `IslandsTransition::{Overlay, Drawer, Sheet, DockMorph, SplitReflow}` so motion collapses automatically to `Transition::none()` / `Spring::NONE` under `is_reduced_motion() || forced_colors`.
   - Look up bundled icons through `hobel_islands::icons` (`binary_search` over the sorted build-time catalog).
5. **Verify across native, wasm, accessibility, and motion:**
   - Run `cargo test -p hobel-islands` and `cargo check -p hobel-islands --target wasm32-unknown-unknown`.
   - Check zero `TestApp::a11y_issues`, zero settled idle frames, and `hobel audit --strict`.
