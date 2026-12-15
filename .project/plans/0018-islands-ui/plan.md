---
document:
  type: "plan"
  id: "PLAN-0018"
  title: "Islands UI design system and workbench primitives"
  description: "Brand-free questionnaire, command-palette, annotation-overlay, and mobile drawer/dock primitives in hobel-kit plus the pure-Rust hobel-islands design-system crate (JetBrains Islands Dark, Deep Navy, Cool Slate) proven across runtime, scene, and motion gates."
  status: "published"
  revision: 3
  created_at: "2026-12-15T12:05:00+01:00"
  updated_at: "2026-12-15T12:50:00+01:00"
  created_by: "agent"
  updated_by: "agent"
  changelog:
    - revision: 3
      reason: "Restored explicit Ctrl/Cmd+Enter -> Review -> Submit, arrow/tab navigation, two-stage Esc keyboard contract, CommandPalette tests, PLAN-0013 Slice 2 dependency clarity, and public hygiene wording"
      changes: ["Restored full questionnaire keyboard contract (↑/↓, ←/→ & Tab, Ctrl/Cmd+Enter -> Review -> Submit, two-stage Esc exiting inline editor before parking) and CommandPalette filter/focus tests in Slice 1", "Clarified CommandPalette runs on existing Kit immediately while IslandsTheme::kit() part overrides consume PLAN-0013 Slice 2", "Referenced root AGENTS.md public hygiene scan without literal path patterns"]
---

# Islands UI design system and workbench primitives

## Outcome

Applications that want an IDE-grade islands shell on desktop/web and a one-thumb navigation-drawer + tool-dock workspace on mobile can depend on `hobel-islands` + `hobel-kit` without custom chrome forks:
- `hobel` owns OS chrome (`ChromeInsets`), system preferences (`system_dark`, `system_contrast`, `system_text_scale`, `is_reduced_motion`, `touch_controls`), focus, IME, and AccessKit / Web DOM bridges.
- `hobel-kit` owns brand-free state machines and accessibility for docked multi-step questionnaires (with priority preemption draft preservation, per-option notes, whole-form notes, previews, tall-option internal scrolling, and a `Review` gate), a `CommandPalette` modal wrapper, a frozen-frame pointer/pen `AnnotationOverlay` with pointer capture and hit-map generation binding, and mobile `NavigationDrawer` + long-press reorderable `ToolDock` composites. (IDE `DockingModel` + dual tool stripes and `Terminal` live in `PLAN-0013` Slices 3–4.)
- `crates/hobel-islands` (`#![forbid(unsafe_code)]`, `hobel-kit` `default-features = false`) owns `IslandsTheme` (`Copy + Hash`), `IslandsScope` (always yielding to `SystemContrast`), centralized `IslandsTransition` motion policy, a build-time sorted icon catalog, and desktop/mobile skins for JetBrains Islands Dark, Deep Navy, and Cool Slate.

## Progress

- **Done** — `hobel-fluent` blueprint (`PLAN-0004`, `PLAN-0015`); `hobel-kit` `SplitPane`, `TabStrip`, `Combobox`, `Menu`, `Popover`, `ToastStack`, `ListView`/`Tree`/`Table`, `Markdown`, `CodeEditor`, `DiffView`, `ProgressCircle`, `Scaffold`, `BottomSheet`, `headless::Drawer`, `TextArea` auto-grow, `Chip`.
- **Now** — Slice 1: upfront visual audit, token & geometry budget sheet, icon license audit, and 4 disjoint brand-free `hobel-kit` primitive units (`QuestionnaireState`, `CommandPalette`, `AnnotationOverlay`, mobile `NavigationDrawer` + `ToolDock`).
- **Next** — Slice 2: `crates/hobel-islands` split into independent units (theme/scope/motion/icons, desktop controls & bottom docks, mobile drawer/dock/sheets, and desktop docking/editor-tabs skins gated on `PLAN-0013` Slice 3) + Tier 1 `hobel::Runtime` & `accessibility_tree()` suite.
- **Later** — Slice 3: Tier 2/3 offscreen scene & 120 Hz `motion-audit` scenarios (`PrewarmEffects`, zero settled idle frames), bundled `.agents/skills/hobel*` updates (`scripts/check_skills.py`), and `scripts/check-local.sh --wasm --tests` gate.

## Current behavior, entry points, and integration boundary

| Area | Verified current files |
|---|---|
| Fluent reference blueprint | `crates/hobel-fluent/src/{theme,theme_scope,motion,icons,shell,title_bar,navigation,controls}.rs`, `crates/hobel-fluent/build.rs`, `crates/hobel-fluent/tests/*.rs` |
| Headless & overlay primitives | `crates/hobel-kit/src/headless/{mod,drawer,popover,tabs,roving,suggestions,dismiss}.rs`, `crates/hobel-kit/src/overlays/`, `crates/hobel-kit/src/commands.rs` |
| Mobile shell primitives | `crates/hobel-kit/src/mobile.rs`, `crates/hobel-kit/src/mobile/{scaffold,sheet,widgets,refresh,swipe,wear}.rs`, `crates/hobel-kit/src/sortable/` |
| Shapes, canvas & zoom/pan | `crates/hobel-core/src/shape.rs`, `crates/hobel-kit/src/zoom_pan/` |
| Bundled icon sets | `crates/hobel-icons/src/`, `crates/hobel-fluent/assets/icons/` |

- Parallel worktrees edit only their assigned new module directories (`<= 800` non-test lines per `.rs` file, `<= 1,000` lines per `*_tests.rs` file, capability-shaped subfolders per `scripts/file-size.sh` and `scripts/folder-shape.sh`).
- Root `Cargo.toml` (`members`, `default-members`, `[workspace.dependencies]`), `Cargo.lock`, `THIRD_PARTY_NOTICES.md`, and shared `crates/hobel-kit/src/lib.rs` / `crates/hobel-islands/src/lib.rs` sorted `mod` / `pub use` lists are edited **exclusively on the `dev` integration branch**.
- Every slice changing public app-facing APIs updates `.agents/skills/hobel/` (and `.agents/skills/hobel-mobile/` for mobile drawer/dock, plus a sibling `.agents/skills/hobel-islands/` skill in Slice 2/3) in the integration commit and passes `python3 scripts/check_skills.py .`.

## Slice 1 — Upfront visual spec and 4 disjoint brand-free `hobel-kit` units

**Goal:** lock measured tokens, geometry budgets, and icon licensing before skinning, and land all four brand-free `hobel-kit` modules in disjoint file paths.

1. **Unit 1A — Visual audit, token sheet & icon license check (`evidence/visual-audit.md`):**
   - Record sampled surface luminance steps, control outlines, radii, and WCAG 2.2 AA contrast ratios (`>= 4.5:1` text, `>= 3.0:1` control outlines) across three dark palettes:
     - `IslandsPalette::JetBrainsDark` (frame `#26282b`, darker floating island `#191a1c`, layer-1/popup `#2b2d30`, layer-2 `#393b40`, selection `#2e436e`, accent `#3574f0`, button fill `#3369d6`, text `#dfe1e5` / `#bcbec4` / `#9296a0`, border `#393b40` / `#72767d`).
     - `IslandsPalette::DeepNavy` (frame `#0f141e`, island `#161d2b`, layer-1 `#1d2638`, selection `#1f3b6e`, accent `#3b82f6`).
     - `IslandsPalette::CoolSlate` (frame `#161a20`, island `#1f252e`, layer-1 `#272f3b`, selection `#274472`, accent `#3d7ef0`).
     - Plus `SystemContrast` forced-colors mapping (always overrides custom palettes).
   - Lock geometry budgets (`±2 pt`): desktop toolbar `44`, tool stripe `48` (icons `20`, tiles `40`; labels mode `80`), island header `40`, tab `32` (`28` compact), list row `32` (`24` compact), frame gap `8`, island radius `10`, row/button radius `4`, tile radius `6`, popup radius `8`, status bar `24`, docked prompt/questionnaire cap `<= 55%` of host pane height; mobile app bar `52`, drawer width `100vw - 20`, bottom tool dock `56` + safe area, touch targets `>= 44`, sheet radius `14`, docked prompt/questionnaire cap `<= 70%` of viewport height.
   - Verify upstream license terms for JetBrains ExpUI / IntelliJ UI SVG icons (Apache-2.0 notice + attribution requirements for `THIRD_PARTY_NOTICES.md`) vs `hobel-icons` Lucide fallback; record the decision and exact attribution notice in `evidence/visual-audit.md`.
2. **Unit 1B — Headless docked questionnaire & preemption-safe priority queue (`crates/hobel-kit/src/headless/questionnaire/`):**
   - Explicit `hobel::machine` state machine (`enum DockQueueState`, `fn step(&mut State, Event) -> Effects`) arbitrating one active dock slot by priority: `Permission` -> `BlockingQuestionnaire` -> `AsyncQuestionnaire` (oldest first within tier), exposing `waiting_items()` for the `N waiting` banner + explicit switcher.
   - **Draft preservation:** every questionnaire's in-progress option selections, custom text, per-option `TextEdit` notes, whole-form `TextEdit` note, active question tab, and scroll offset stay intact in `DockQueueState` when preempted by a higher-priority `Permission` or when parked (`Esc` -> compact `Question waiting` state) and reopened.
   - `QuestionnaireModel` supporting `QuestionKind::{Single, Multi, Text}`, `required: bool`, `allow_custom: bool`, at most one `recommended` option, per-option `detail`, per-option collapsible preview slot, per-option inline `TextEdit` note (`n`), whole-form `TextEdit` note (`f`), step/tab navigation (`←/→`, `Tab` bar, `Back`/`Next`), and a mandatory `Review` step gating `Submit` on required answers (counting distinct option IDs + non-blank allowed custom text: `Single <= 1`, `Required >= 1`, `Text` zero option IDs; duplicate IDs rejected).
   - **Tall-option & complete keyboard/IME invariants:** option list uses continuous inner scrolling (never snapping solely by whole items when a single option + expanded preview/note exceeds the `55%`/`70%` dock height cap, so tall previews and note editors remain 100% reachable without clipping or trapping scroll); `↑`/`↓` (`Home`/`End`) move option highlight, `←`/`→` and step tabs switch questions, `Enter` picks/advances (`Space` toggles multi), `Ctrl/Cmd+Enter` jumps to `Review` from any question and submits from `Review`, and `Esc` exits an active inline `TextEdit` (restoring focus to the option list) before a subsequent `Esc` parks the dock; single-key shortcuts (`1..=9`, `n`, `p`, `f`, `Space`) act only when focus is on the option list (never inside a `TextEdit` or while IME `is_composing`), while `Tab`/`Shift+Tab` reaches every interactive control inside the dock.
3. **Unit 1C — `CommandPalette` modal (`crates/hobel-kit/src/overlays/command_palette/`):**
   - Composes `CommandSet`, `ComboboxState` / `search::Fold` fuzzy ranking, category filter chips, shortcut badges, modal focus trap, and `Esc` focus restoration into a reusable widget styled via existing `hobel_kit::Kit` today (and adopting `PLAN-0013` Slice 2 `InputPartStyle` / `PopupListPartStyle` builders once `PLAN-0013` Slice 2 merges).
4. **Unit 1D — Frozen-frame `AnnotationOverlay` (`crates/hobel-kit/src/overlays/annotation/`):**
   - Explicit `enum MarkState` (`Viewing`, `Freezing { request_gen }`, `Editing { frame_gen, hit_map_digest }`, `Drawing { frame_gen, hit_map_digest, pointer_id, tool, origin, points }`) supporting `MarkTool::{Pin, Circle, Box, Arrow, Freehand}`:
     - Entering mark mode freezes the target image/preview frame **and** binds a caller-supplied `(frame_gen, hit_map_digest)` snapshot (`recapture_required` if generation mismatches), suppresses pointer/key interaction with underlying controls, and captures **one** active `pointer_id` while drawing (ignoring secondary pointers; `Esc` or pointer cancel discards only the unfinished stroke while preserving committed marks).
     - Inverts display transform (`ZoomPan` / letterbox / offset / DPI scale) to normalized `[0.0, 1.0]` source coordinates, rejects starts outside `[0, 1]^2`, clips continuing strokes to frame edges, rejects degenerate zero-area shapes, computes tight normalized ink bounding boxes (stroke + pin + arrowhead), queries `hit_test(frame_gen, norm_pt)` at pin / arrow-tip / box-or-circle center / first freehand point, assigns 1-based numbered badges + per-mark `TextEdit` notes, and supports `undo` / `redo` / `delete`.
5. **Unit 1E — Mobile `NavigationDrawer` & long-press reorderable `ToolDock` (`crates/hobel-kit/src/mobile/{navigation_drawer,tool_dock}/`):**
   - `NavigationDrawer`: composes `headless::Drawer` (`DrawerEdge::Left`) with `width = viewport_w - edge_gap` (default `20 pt` scrim sliver, no `320 pt` cap), fixed full-row-clickable close header, single middle scroller (route switcher + active route list), fixed footer slot, `RouteTapPolicy::{KeepOpen, CloseDrawer}`, modal focus trap, and `inert` background.
   - `ToolDock`: in-workspace bottom (or top) tool switcher (`56 pt` + bottom safe area, auto-hidden when `Cx::keyboard_inset() > 0`), active underline indicator, numeric tabs-sheet trigger, **touch long-press drag-to-reorder state machine** (timed hold threshold via `Tx::clock` + `Tx::wake_at`, live insertion gap preview, pointer-cancel rollback, zero idle timers) **plus** accessible keyboard/sheet `move_item(from, to)` actions.

**Slice 1 Tests & Done-when:**
  - Questionnaire preemption draft survival, tall-option (> viewport cap) scroll reachability, `↑/↓` + `←/→` + `Ctrl/Cmd+Enter` -> `Review` -> `Submit` flow, two-stage `Esc` (inline `TextEdit` exit -> dock park), `Review` required gate, and IME/text-input shortcut isolation.
  - `CommandPalette` fuzzy filtering, category chip narrowing, keyboard activation, and `Esc` focus restoration to trigger.
  - `AnnotationOverlay` single-pointer capture, secondary-pointer ignore, unfinished-stroke `Esc` cancel, letterboxed/zoomed coordinate inversion, and stale `frame_gen` rejection.
  - `NavigationDrawer` full-header close + `ToolDock` long-press timer hold/drag/cancel reorder + keyboard-inset auto-hide.
- `evidence/visual-audit.md` committed and `python3 scripts/check_skills.py .` green.

## Slice 2 — `crates/hobel-islands` design-system crate (4 bounded units)

**Goal:** ship `crates/hobel-islands` (`#![forbid(unsafe_code)]`, `hobel-kit` `default-features = false`), keeping desktop controls/docks/mobile independent of `PLAN-0013` Slice 3 and gating only `EditorTabs`/docking shell skins on `PLAN-0013` Slice 3's merged `DockingModel`.

1. **Unit 2A — Theme, scope, motion & icon catalog (`crates/hobel-islands/{Cargo.toml,AGENTS.md,README.md,build.rs}`, `src/{theme,theme_scope,motion,icons}.rs`):**
   - `#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub struct IslandsTheme` (`palette: IslandsPalette`, `density: IslandsDensity::{Comfortable, Compact}`, `sidebar_surface: SidebarSurface::{Island, OnFrame}`, `stripe_labels: bool`), `from_context(cx)` (honoring `cx.system_contrast()`, `is_reduced_motion()`, `system_text_scale()`), `for_window(cx)`, and `kit(&self) -> hobel_kit::Kit` (gated on `PLAN-0013` Slice 2 part-override builders for outlined inputs, popups, tabs, and scrollbars).
   - `IslandsScope` propagating subtree overrides to triggers and anchored overlays while always yielding to `SystemContrast`.
   - `motion.rs`: `IslandsTransition::{Overlay, Drawer, Sheet, DockMorph, SplitReflow}` collapsing to `Transition::none()` / `Spring::NONE` when `reduced_motion || forced_colors`.
   - `build.rs` + `icons.rs`: sorted static icon lookup (`binary_search`) from the Slice 1 audited icon set.
2. **Unit 2B — Controls, status bar & flush bottom docks (`src/{controls,toolbar,status_bar,dock_card}.rs`, after Unit 2A):**
   - JetBrains-style outlined buttons (`4 pt`), rows (`32`/`24 pt` with `16 pt` status slot), tiles & single-sided `3 pt` accent bar-cards (`6 pt`), popups/menus/pickers (`8 pt`), `#2e436e` focused selection, `44 pt` `MainToolbar` (`ChromeInsets`-aware), `24 pt` `StatusBar`, and flush composer-slot `PermissionDock` / `QuestionnaireDock` skins (`<= 55%` pane height cap, pinned header/tabs/footer, scrollable option body).
3. **Unit 2C — Mobile skins (`src/mobile/{app_bar,drawer,tool_dock,composer_box,sheets}.rs`, after Unit 2A):**
   - `52 pt` `PhoneAppBar` (drawer trigger + attention dot left, optional Back, `17 pt` title + eyebrow, Search + circular `ProgressCircle` context-ring trigger right), `100vw - 20 pt` `IslandsDrawer`, `56 pt` long-press reorderable `IslandsToolDock`, slim `<= 96 pt` idle `ComposerBox`, `<= 70%` viewport `MobileQuestionnaireDock`, and `14 pt`-radius bottom sheets.
4. **Unit 2D — Desktop islands, tool stripes & editor tabs (`src/{shell,tool_stripe,island,editor_tabs}.rs`, gated on `PLAN-0013` Slice 3 `DockingModel` + `ToolStripeModel`):**
   - Frame (`surface.frame`) + floating `10 pt`-radius islands (`surface.island`, `8 pt` gaps, `SidebarSurface::OnFrame` toggle), `48`/`80 pt` `ToolStripe` (4-group drag-drop indicator, collapsed-active bar), `40 pt` `IslandHeader` (maximise/restore, hide), and `EditorTabs` (hover maximise pill, dirty/pin dots, 5-zone split drop preview, `Restore` header pill).
5. **Tier 1 `hobel::Runtime` & AccessKit suite (`crates/hobel-islands/tests/{controls,questionnaire,mobile,shell,theme_scope}.rs`):**
   - Pointer, keyboard-only, IME, `200%` text scale, `360x740` / `390x844` / `1024x768` / `1440x900` resizes, and `SystemContrast` forced-colors assertions against Slice 1 geometry budgets, focus restoration, and zero `TestApp::a11y_issues`.

**Slice 2 Tests & Done-when:**
- `cargo test -p hobel-kit -p hobel-islands` (real GPU on GPU hosts; `HOBEL_ALLOW_NO_GPU=1` + `--features hobel/test-gpu-noop` only on GPU-less containers, reported separately) + `cargo check -p hobel-kit -p hobel-islands --target wasm32-unknown-unknown` + `bash scripts/file-size.sh` + `.agents/skills/hobel-islands/` (`python3 scripts/check_skills.py .`).

## Slice 3 — Motion audit, skills verification, and workspace gate (sparse)

- Add `islands-drawer`, `islands-sheet`, `islands-dock-morph`, and `islands-maximise` (normal + reduced-motion) scenarios to `scripts/motion-audit`, verify `PrewarmEffects` eliminates first-open hitches (`p99 <= 12.5 ms`, max `<= 33 ms`, `0` presented frames over a `2 s` settled idle window).
- Run `bash scripts/check-local.sh --wasm --tests` and public-repo diff scan before every commit.

## What not to do

- Never put product-specific domain types into `hobel-kit` or `hobel-islands`, never add public fields to Hobel's literal-constructed structs, and never read/write `std::fs` in persistence state.
- Never bypass `SystemContrast` forced-colors or animate under `is_reduced_motion() || forced_colors`.
- Run the staged-diff public-repository hygiene check from root `AGENTS.md` before every commit and keep out personal paths, machine names, session IDs, and private repo names.
