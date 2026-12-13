---
document:
  type: "plan"
  id: "PLAN-0017"
  title: "Author, validate, and drift-guard the hobel skill family (hub + hobel-* satellites)"
  description: "Build the portable .agents/skills/hobel hub skill and 4 focused hobel-* satellite skills (hobel-mobile, hobel-fluent, hobel-graphics, hobel-performance) with automated anti-drift CI, compile-checked snippets, AGENTS.md cross-update rules, and baseline evals."
  status: "draft"
  revision: 3
  created_at: "2026-12-13T20:41:37+01:00"
  updated_at: "2026-12-13T21:04:48+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 3
      reason: "Record completed Slices 1-4 and eval fixtures; keep Slice 5 live baseline runs and Slice 6 CLI install open"
      changes: ["Updated progress after shipping .agents/skills/hobel*, .claude/skills symlink, scripts/check_skills.py, skill_snippets test, AGENTS.md rules, and eval JSON fixtures"]
---

# Author, validate, and drift-guard the `hobel` skill family (`hobel` + `hobel-*`)

Resolves [B-0039](../../backlog/B-0039-hobel-agent-skill.md).

## Outcome

Any coding agent (OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, GitHub Copilot) can load the complete **`hobel`** hub skill from `.agents/skills/hobel/` to build fast, accessible, visually verified cross-platform Hobel apps out of the box, and pull in one of **4 narrow `hobel-*` satellite skills** (`hobel-mobile`, `hobel-fluent`, `hobel-graphics`, `hobel-performance`) when deep specialist workflows apply — mirroring the proven `rust` + `rust-*` pattern. Every volatile fact across the entire family (CLI commands, `Hobel.toml` schema, `[patch.crates-io]` list, paths, and Rust snippets) is mechanically validated in `scripts/check-local.sh` and CI so skills cannot drift as Hobel evolves.

## Skill family map (hub + 4 satellites)

Keeping the family small (5 skills total, non-overlapping triggers) avoids the catalog shadowing penalty measured at scale while keeping the hub crisp and self-sufficient:

| Skill | Role | Trigger boundary | Pairs with |
| --- | --- | --- | --- |
| **`hobel`** (hub) | Complete end-to-end app-building skill: scaffolding (`Hobel.toml`, `[patch.crates-io]`), plain state `S` + `hobel::machine`, Taffy layout & `El` tree, `hobel-kit` components & overlays, `Kit` / `Kit::from_palette` theming, springs & transitions, desktop/web/mobile fundamentals, accessibility/i18n/RTL, efficient-by-construction budgets, and headless visual verification (`hobel screenshot`, `--snap`, `--tree`, `TestApp`, `hobel audit`). | Default skill whenever creating, editing, styling, reviewing, or testing any Hobel app, `Hobel.toml`, or `hobel-kit` UI. | `rust`, `ui-ux-design` / `ui-ux-implementation` / `ui-ux-testing` |
| **`hobel-mobile`** (satellite) | Deep Android, iOS, and Wear OS mobile UX/UI & native capabilities: mobile `Scaffold`/`NavigationBar`/`BottomSheet`/`PullToRefresh`/`SwipeActionRow`/`WearScaffold`, `Navigator` + predictive back + edge swipe, `safe_area` vs `WindowInsetsAnimation` keyboard avoidance, IME/haptics/touch targets, Android OS bridges (SAF pickers, Camera2/capture, AAudio/`MediaControls`, Keystore, biometrics, location, connectivity, share, Custom Tabs OAuth, Direct Boot alarms, home widgets, app shortcuts, `JobScheduler`), APK/AAB/AAR & iOS `.app`/`.ipa`/XCFramework packaging, and current platform limits. | Use on top of `hobel` when building mobile-specific UX, Android/iOS capabilities, Wear OS screens, `android_main!`, `AndroidManifest.xml`, AAR/XCFramework embedding, or packaging APKs/AABs/IPAs. | `hobel`, `android-testing` |
| **`hobel-fluent`** (satellite) | Fluent 2 desktop & productivity app UI over `crates/hobel-fluent`: `FluentTheme`/`FluentScope`/`FluentDensity`/`FluentElevation`, `TitleBar`, `NavigationView`, `MenuBar`/`CommandBar`/`Ribbon`, `DataGrid`/`Table`, `CalendarView`/`TimePicker`/`ColorPicker`, `Toaster`/`TeachingTip`/`Flyout`, Windows Mica/Acrylic, and forced-colors/contrast verification. | Use on top of `hobel` when building or styling an app using `hobel-fluent` or targeting Windows / Fluent 2 desktop design conventions. | `hobel` |
| **`hobel-graphics`** (satellite) | Custom GPU effects, shaders, lighting, vector canvases, and media surfaces: `Compositor<S>` + `El::effect`, `hobel-fx` (glow, pulse, aurora, liquid metal, mesh gradients), `hobel-light` (2D SDF GI/glass), custom WGSL `El::shader`, vector `Shape`/`Path`/SVG `canvas`, `NativeSurface` / `Player` / `CameraStream`, and `hobel-ref` differential checks. | Use on top of `hobel` when adding custom shaders, lighting/glass, `hobel-fx`/`hobel-light`, custom `Compositor` passes, vector canvas art, or live video/camera surfaces. | `hobel` |
| **`hobel-performance`** (satellite) | Hobel-specific measurement and optimization passes (analogous to `rust-performance` for Hobel's frame pipeline): `hobel audit --strict`, `HOBEL_PAINT_KEEP_STRICT=1`, `scripts/motion-audit`, `--trace`/`--strip`/`--profile perf` paired medians, `Live<T>` + `Tx::live_only()`, `Cx::layout_size`, `memo`/`Tracked<T>`, `virtual_rows`, `on_ready` + `tx.instant()` + `CpuFirst` cold-start tuning, zero idle GPU submissions, bounded pixel caches, and Android TBDR/`PipelineCache` tuning. | Use on top of `hobel` (and alongside `rust-performance`) for a Hobel optimization pass, jank/stutter diagnosis, slow startup, idle CPU/GPU drain, or pre-release performance gate. | `hobel`, `rust-performance` |

## Progress

- **Done** — Slices 1–4 implemented and verified: canonical `.agents/skills/hobel/` hub + 4 satellites (`hobel-mobile`, `hobel-fluent`, `hobel-graphics`, `hobel-performance`), `.claude/skills -> ../.agents/skills` symlink, `scripts/check_skills.py` + `scripts/check_skills_tests.py` (8 tests) wired into `scripts/check-local.sh` and `.github/workflows/file-size.yml`, `crates/hobel-fluent/tests/skill_snippets.rs` compile+runtime test passing, `AGENTS.md` cross-update rules + `README.md` docs updated, and `evals/triggers.json` (30 train/val queries) + `evals/evals.json` (5 app tasks) authored.
- **Now** — Slice 5: run live trigger and without-skill vs with-skill baseline evaluations against the eval fixtures and record deltas in `evidence/benchmark.json`.
- **Next** — Slice 6: add `hobel skill install` / `hobel create --with-skill` CLI distribution, then close and delete `PLAN-0017` and `B-0039`.

## Design principles (grounded in 2026 Agent Skills evidence + `rust`/`rust-*` style)

1. **Hub is complete, satellites are deep and non-overlapping:** An agent loading *only* `hobel` can ship a clean, fast, verified desktop/web/mobile Hobel app without needing a satellite. Each `hobel-*` satellite starts with a one-line scope boundary ("General Hobel conventions live in `hobel`; this skill owns X") and never duplicates hub rules.
2. **Portable frontmatter only in canonical `.agents/skills/`:** `name`, `description`, `license`, `compatibility`, and string-only `metadata` (`version`, `created`, `updated`, `verified`, `owner`, `delete-when`, `keywords`). No vendor-only frontmatter (`hooks`, `allowed-tools`, `paths`, `context`, `model`) in the repo-shipped canonical skills so they load cleanly on OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, and Copilot.
3. **One canonical tree, zero copies:** Canonical skills live at `.agents/skills/hobel*`; `.claude/skills -> ../.agents/skills` relative symlink keeps Claude Code in lockstep with zero drift.
4. **Progressive disclosure & line discipline:** Keep `hobel/SKILL.md` `<= 450` lines (500-line hard cap) and each satellite `SKILL.md` `<= 250` lines. Move bulky reference tables into flat, one-level `references/*.md` files with explicit *when-to-read* rows in the workflow table.
5. **Clear routing descriptions:** Each `description` stays concise (350–650 chars, `<= 1,024` spec cap), states what + when + concrete user triggers, and names sibling satellites in the hub description (just like `rust/SKILL.md` names `rust-performance`, `rust-port`, `rust-storage`, `rust-openapi-utoipa`).
6. **Never duplicate repo `AGENTS.md`:** Hobel framework-contributor rules (file-size caps, vendoring patches, `dev` fast-forward policy) stay in `AGENTS.md`. Skills teach **building apps with Hobel**.
7. **Mechanical anti-drift beats prose:** Every volatile fact (CLI commands, `Hobel.toml` keys, `[patch.crates-io]` entries, repo paths, Rust code snippets) is validated by `scripts/check_skills.py` in `scripts/check-local.sh` and PR CI.

## Current behavior and entry points

| Area | Current files |
| --- | --- |
| Framework & component docs | `README.md`, `crates/hobel/README.md`, `crates/hobel-kit/README.md`, `crates/hobel-fluent/README.md`, `crates/hobel-cli/README.md` |
| Platform guides | `ANDROID.md`, `IOS.md`, `WEB.md` |
| Authoritative sources for drift checks | `Cargo.toml` (`[patch.crates-io]`), `crates/hobel-cli/src/args/mod.rs`, `crates/hobel-cli/src/config/parse.rs`, `crates/hobel/src/lib.rs`, `crates/hobel-kit/src/lib.rs`, `crates/hobel-fluent/src/lib.rs`, `examples/README.md` |
| Local & CI check gates | `scripts/check-local.sh`, `scripts/check_artifacts.py`, `scripts/check_hobel_pins.py`, `.github/workflows/file-size.yml` |
| Repo agent rules | `AGENTS.md`, `crates/hobel/AGENTS.md`, `crates/hobel-kit/AGENTS.md`, `crates/hobel-fluent/AGENTS.md`, `crates/hobel-cli/AGENTS.md` |
| App scaffolder | `crates/hobel-cli/src/new.rs` |

---

## Slice 1 — Canonical `hobel` hub skill (`.agents/skills/hobel/`)

**Goal:** Write the complete, self-sufficient `hobel` hub skill that covers 80% of cross-platform Hobel app work cleanly and routes specialist tasks to its `references/` and `hobel-*` satellites.

**Writable paths:**
- `.agents/skills/hobel/SKILL.md`
- `.agents/skills/hobel/references/setup-and-cli.md`
- `.agents/skills/hobel/references/core-architecture.md`
- `.agents/skills/hobel/references/ui-ux-craft.md`
- `.agents/skills/hobel/references/platform-desktop.md`
- `.agents/skills/hobel/references/platform-web.md`
- `.agents/skills/hobel/references/verification.md`
- `.claude/skills` (relative symlink `../.agents/skills`)

**Tasks:**
- [ ] Write `.agents/skills/hobel/SKILL.md` (`<= 450` lines, portable frontmatter naming the 4 sibling satellites `hobel-mobile`, `hobel-fluent`, `hobel-graphics`, `hobel-performance`):
  1. **Foundation note**: sits on top of `rust` (and pairs with `ui-ux-design` / `ui-ux-implementation` / `ui-ux-testing` when available).
  2. **Workflow & routing table**: ordered 6-step build loop (scaffold/pin -> state & machines -> shell & design system -> layout/motion/a11y -> efficient-by-construction invariants -> headless/visual verification) + table mapping tasks to `references/*.md` and the 4 `hobel-*` satellites.
  3. **Minimal compiling starter** showing `AppSpec`, keyed `El`, `Kit::for_cx`, `hobel_kit::root`, `Spring`, `on_ready`.
  4. **Efficient-by-construction defaults & guide budgets** (zero idle GPU submissions, `on_ready` + `tx.instant()`, `Cx::layout_size`, `Live<T>` + `Tx::live_only()`, `virtual_rows`, `memo`, bounded pixel caches, no frame-loop file I/O, no `std::fs` in web-shared code; link to `hobel-performance` for profiling passes).
  5. **High-signal Gotchas**: `[patch.crates-io]` non-inheritance (all 10 crates at one URL + `rev`), capital-`H` `Hobel.toml`, `android_main!` immediate return, `bottom.max(cx.keyboard_inset())`, `hobel_kit::root` overlay mounting, builder-only types (`AppSpec`, `Env`, `Elevation`, `PaletteSeed`, `OverlaySpec`, `TextStyle`, `RunOptions`, `ScrollSpec`, `Span`, `ByteFrame`, `SurfaceDraw`, `LayerSpec`), and shallow markdown/flex nesting on `wasm32`/iOS/Android.
  6. **Required verification gate**: `hobel check --pins-only`, `hobel audit --strict`, `hobel test --headless` (`HOBEL_PAINT_KEEP_STRICT=1`), `hobel screenshot -o ... --tree`, and inspecting the rendered PNG.
- [ ] Write the 6 flat `references/*.md` files under `.agents/skills/hobel/references/` (one level deep, no cross-chains):
  - `setup-and-cli.md`: `hobel create`, `Hobel.toml`, flavors, `--define`, `[patch.crates-io]` pin table, `hobel run`/`build`/`check`/`audit`/`doctor`/`screenshot`/`inspect`.
  - `core-architecture.md`: `AppSpec`, Taffy defaults (`flex-shrink: 0`, `border-box`), keys, `Tx`/`Cx`, `Live<T>`, `Tracked<T>`/`memo`, `virtual_rows`/`virtual_list`, `hobel::machine`, `Latest<T>`, `task::spawn`/`serve`, `AppDirs`/`Prefs`, `Credentials`.
  - `ui-ux-craft.md`: `Kit` vs `Kit::from_palette` vs `hobel-fluent`, typography/spacing/elevation/contrast/forced-colors, complete `hobel-kit` component picker (controls, overlays, streaming `Markdown`/`Mermaid`/`Math`/`CodeEditor`/`DiffView`/`Tree`/`Table`/`Chart`), `Spring`/`Scene`/`Transition`/`El::matched`/`GrowTrack`/reduced motion, accessibility (`role`/`label`/`LiveRegion`, >=44 pt touch targets, `Kit::for_cx`), `hobel-i18n` & RTL (`El::dir`).
  - `platform-desktop.md`: `run_windows`, `WindowTitlebar`, `SplitView`/`SplitPane`/`Sidebar`/`TabStrip`, native menus/trays/shortcuts, `SystemMaterial` (macOS Glass/Popover/Sidebar, Windows Mica/Acrylic, Wayland blur), `OverlaySpec`, `drag_out`/`on_drop_files`, native dialogs.
  - `platform-web.md`: `wasm32`, `wasm-bindgen-cli` lock match, `hobel run -d web`, `scripts/web-build.sh`, `CpuFirst`, `App::dev_state`, no `std::fs`, `App::canvas_id`, DOM a11y mirror, WebGPU/WebGL2 caveats.
  - `verification.md`: `hobel screenshot`, `--snap`/`--tree`/`--script`/`--trace`/`--strip`/`--video`/`--html`, `hobel run --mobile`, `HOBEL_INSPECT=1` + `hobel inspect`, `TestApp::{phone,tablet,watch}` + `a11y_issues`, `hobel audit`, `HOBEL_PAINT_KEEP_STRICT=1`, `scripts/motion-audit`.
- [ ] Create relative symlink `.claude/skills -> ../.agents/skills`.

**Done when:** `.agents/skills/hobel/SKILL.md` (`<= 450` lines) and all 6 references exist, `.claude/skills/hobel/SKILL.md` resolves via symlink, and every command/path is real.

---

## Slice 2 — Four focused `hobel-*` satellite skills

**Goal:** Author the 4 specialist satellite skills with crisp triggers, explicit boundaries back to `hobel`, and concise `references/` where needed.

**Writable paths:**
- `.agents/skills/hobel-mobile/SKILL.md` + `references/android-capabilities.md` + `references/ios-and-packaging.md`
- `.agents/skills/hobel-fluent/SKILL.md` + `references/components-and-theming.md`
- `.agents/skills/hobel-graphics/SKILL.md` + `references/fx-light-and-media.md`
- `.agents/skills/hobel-performance/SKILL.md` + `references/culprits-and-profiling.md`

**Tasks:**
- [ ] **`hobel-mobile`** (`<= 250` lines `SKILL.md` + 2 references):
  - Mobile shell & UX patterns (`Scaffold`, `TopAppBar`, `NavigationBar`, `BottomSheet` detents, `PullToRefresh`, `SwipeActionRow`, `FloatingActionButton`, `ListTile`, `WearScaffold`, `Navigator` + predictive back + edge swipe, `Kit::for_cx` >=44 pt touch targets, haptics, `InputMode`).
  - Safe area vs `keyboard_inset` (`WindowInsetsAnimation`), lifecycle (`android_main!` immediate return, `on_visibility`/`on_focus`/`on_rest`/`on_memory_warning`), Android capabilities matrix (SAF pickers, Camera2/capture, AAudio/`MediaControls`, Keystore, biometrics, location, connectivity, share, Custom Tabs OAuth, Direct Boot alarms, home widgets, app shortcuts, `JobScheduler`), Gradle-free APK/AAB + optional AAR + iOS `scripts/ios-app`/`ios-lib`, mobile testing (`--mobile`, `TestApp::{phone,tablet,watch}`, emulator/TalkBack), and explicit honest limits (no `PlatformView` WebView/Maps yet, no `armeabi-v7a`, no Android Autofill/FCM yet, iOS media/notify stubbed).
- [ ] **`hobel-fluent`** (`<= 200` lines `SKILL.md` + 1 reference):
  - Fluent 2 architecture over `hobel-kit::headless` (`default-features = false` on `hobel-kit`), `FluentTheme`/`FluentScope`/`FluentDensity`/`FluentElevation`, `TitleBar`, `NavigationView`, `MenuBar`/`CommandBar`/`Ribbon`, `DataGrid`/`Table`, `CalendarView`/`TimePicker`/`ColorPicker`, `Toaster`/`TeachingTip`/`Flyout`, `Avatar`/`Persona`, Windows Mica/Acrylic (`windows-system-material`), forced-colors/high-contrast verification, `cargo run -p hobel-fluent --example gallery` scenes.
- [ ] **`hobel-graphics`** (`<= 200` lines `SKILL.md` + 1 reference):
  - `Compositor<S>` + `El::effect` slots, `hobel-fx` (`FxLayer`/`FxRenderer`, glow, pulse, electric, fire, distort, shimmer, aurora, procedural `FillStyle`s), `hobel-light` (`GlassRenderer`/`LightRenderer` 2D SDF GI/glass), custom per-element WGSL `El::shader`, vector `Shape`/`Path`/SVG `canvas`, `NativeSurface` / `Player` / `CameraStream`, `backdrop_blur` & `SystemMaterial`, and `hobel-ref` differential verification.
- [ ] **`hobel-performance`** (`<= 220` lines `SKILL.md` + 1 reference):
  - Measure-first workflow matching `rust-performance` tailored to Hobel's frame pipeline: baseline with `--profile perf` paired alternating medians + `--trace` + `hobel audit --strict` + `HOBEL_PAINT_KEEP_STRICT=1` + `scripts/motion-audit`; symptom -> Hobel culprit table (view rebuilds on scroll -> `Cx::layout_size`/`Live<T>`/`Tx::live_only()`, unbounded lists -> `virtual_rows`/`memo`, slow cold start -> `on_ready`/`tx.instant()`/`CpuFirst`/prewarm, idle drain -> `poll` returning false + stopped loops, memory growth -> bounded decoded-pixel caches, frame-loop file I/O -> worker tasks, Android TBDR/shader stalls -> `PipelineCache`/Classic atlas/avoiding unnecessary `COPY_SRC`).

**Done when:** All 4 satellite skills exist with clear non-overlapping boundaries back to `hobel`, each `SKILL.md <= 250` lines, and all references are flat (depth 1).

---

## Slice 3 — Automated skill validator & anti-drift CI (`scripts/check_skills.py`)

**Goal:** Fail fast locally and in CI whenever any skill in the `hobel` family violates the Agent Skills spec or drifts from live Hobel code.

**Writable paths:**
- `scripts/check_skills.py`
- `scripts/check_skills_tests.py`
- `scripts/check-local.sh`
- `.github/workflows/file-size.yml`
- `crates/hobel-kit/tests/skill_snippets.rs` (or `crates/hobel/tests/skill_snippets.rs`)

**Tasks:**
- [ ] Implement `scripts/check_skills.py` (Python 3.11+ stdlib only, matching `scripts/check_artifacts.py`):
  1. **Spec & portability gate (hard fail across all `.agents/skills/*/SKILL.md`):**
     - Verify `.claude/skills` symlink points to `../.agents/skills`.
     - Parse YAML frontmatter; require `name` (1–64 chars, `^[a-z0-9]+(-[a-z0-9]+)*$`, equals parent directory) and `description` (1–1,024 chars, concrete trigger phrasing).
     - Reject vendor-only frontmatter keys (`allowed-tools`, `hooks`, `paths`, `globs`, `context`, `model`, `effort`, `user-invocable`, `alwaysApply`) in canonical `.agents/skills/`.
     - Enforce line budgets (`hobel/SKILL.md <= 500`, warn `> 450`; satellite `SKILL.md <= 300`, warn `> 250`), allowed subdirs (`references/`, `scripts/`, `assets/`, `evals/`), zero orphan unlinked files in `references/`, and max reference depth 1.
     - Verify cross-links between `hobel` and every `hobel-*` satellite exist (every `hobel-*` satellite must be listed in `hobel/SKILL.md`, and every satellite listed in `hobel/SKILL.md` must exist).
  2. **Security & public-repo hygiene gate (hard fail):**
     - Reject host-specific absolute paths, tailnet hostnames (except `host.example.ts.net`), session IDs, secrets, and `curl|sh` / `chmod 777` patterns (same hygiene rules as `scripts/check-local.sh`).
  3. **Live Hobel anti-drift cross-checks (hard fail):**
     - Parse `[patch.crates-io]` keys from root `Cargo.toml` and assert exact set equality with the `[patch.crates-io]` block in `.agents/skills/hobel/references/setup-and-cli.md`.
     - Parse top-level CLI subcommands from `crates/hobel-cli/src/args/mod.rs` and assert every `hobel <cmd>` cited across all skills is valid and no primary subcommand is missing from `setup-and-cli.md`.
     - Parse `Hobel.toml` section/capability keys from `crates/hobel-cli/src/config/parse.rs` and assert documented keys in `setup-and-cli.md` and `hobel-mobile` match real parser keys.
     - Verify every repo-relative path cited in any skill exists on disk.
- [ ] Add compile-checked Rust snippet verification (`skill_snippets.rs` test or extractor) for fenced blocks marked ```` ```rust,hobel-skill-check ```` so public API signature changes break tests immediately.
- [ ] Add unit tests in `scripts/check_skills_tests.py` covering every failure mode (bad frontmatter, name/dir mismatch, vendor key, broken link, nested ref, orphan ref, missing satellite cross-link, stale `[patch.crates-io]`, unknown `hobel <cmd>`, stale path).
- [ ] Wire `python3 scripts/check_skills.py .` into `scripts/check-local.sh` and `.github/workflows/file-size.yml`.

**Tests:**
- `python3 -m unittest scripts/check_skills_tests.py`
- `python3 scripts/check_skills.py .`
- `bash scripts/check-local.sh`

**Done when:** Changing `[patch.crates-io]`, renaming a `hobel` CLI subcommand, adding a `Hobel.toml` capability without documenting it, deleting a referenced file, or breaking a checked Rust snippet fails `scripts/check_skills.py` / tests with an exact file:line error.

---

## Slice 4 — Repo anti-drift rules (`AGENTS.md`) & `README.md`

**Goal:** Make every contributor and coding agent update the matching skill in the same commit as any user-facing change.

**Writable paths:**
- `AGENTS.md`
- `crates/hobel/AGENTS.md`
- `crates/hobel-kit/AGENTS.md`
- `crates/hobel-fluent/AGENTS.md`
- `crates/hobel-cli/AGENTS.md`
- `README.md`

**Tasks:**
- [ ] Add an **Agent Skills (`.agents/skills/hobel*`)** cross-update rule to root `AGENTS.md` under `## Changes` and `## Commands`:
  - Map changes to owning skill: core/Kit/CLI/pins/web -> `hobel`; Android/iOS/Wear -> `hobel-mobile`; Fluent -> `hobel-fluent`; `hobel-fx`/`hobel-light`/shaders/media -> `hobel-graphics`; perf/audit/motion-audit -> `hobel-performance`.
  - Run `python3 scripts/check_skills.py .` after any change touching user-facing APIs, CLI, `Hobel.toml`, or `[patch.crates-io]`.
  - Never edit `.claude/skills` directly (symlink to `.agents/skills`).
- [ ] Add concise one-line skill cross-update rules to `crates/hobel/AGENTS.md`, `crates/hobel-kit/AGENTS.md`, `crates/hobel-fluent/AGENTS.md`, and `crates/hobel-cli/AGENTS.md`.
- [ ] Update `README.md` ("Use it with your agent") to point users at `.agents/skills/hobel*` (checkout discovery or installing across OpenCode, Claude Code, Codex, Cursor, `npx skills`).

**Done when:** Every user-facing crate `AGENTS.md` routes changes to the right skill and `python3 scripts/check_skills.py .` passes.

---

## Slice 5 — Hub + satellite trigger optimization & baseline evals

**Goal:** Verify that the hub and satellites route cleanly without shadowing each other and measurably beat a no-skill baseline.

**Writable paths:**
- `.agents/skills/hobel/evals/triggers.json`
- `.agents/skills/hobel/evals/evals.json`
- `evidence/` inside this plan directory (created during Slice 5 for transient eval transcripts & `benchmark.json`; deleted when `PLAN-0017` closes)

**Tasks:**
- [ ] Author `triggers.json` with 30 realistic queries split 60/40 train/validation covering:
  - Hub-only triggers (`hobel` loads, satellites stay quiet).
  - Hub + specific satellite triggers (`hobel` + `hobel-mobile`, `hobel` + `hobel-fluent`, `hobel` + `hobel-graphics`, `hobel` + `hobel-performance`).
  - Near-miss negatives (Flutter/Tauri app, pure-Rust non-UI CLI, modifying Hobel's own `vendor/` patches, React app).
- [ ] Author `evals.json` with 5 realistic end-to-end app tasks (desktop `hobel-kit`, Android mobile app, Fluent 2 Windows/desktop app, `hobel-fx`/shader surface, and 120 Hz scroll/cold-start perf optimization).
- [ ] Run each eval **without** vs **with** skills, grade objective assertions (compiles, `hobel check --pins-only`, `hobel audit --strict`, `HOBEL_PAINT_KEEP_STRICT=1` tests, `a11y_issues` empty, visual PNG verified), record deltas in `evidence/benchmark.json`, and prune any over-prescriptive or wasted instructions.

**Done when:** Validation routing accuracy >= 90% with zero hub/satellite confusion, and `with_skill` beats `without_skill` across compilation, `hobel audit`, a11y, and visual quality without regressions.

---

## Slice 6 — Distribution & `hobel create` integration (sparse)

- Add `hobel skill install [--dir .agents/skills] [--all | --only hobel,hobel-mobile]` (and/or `hobel create --with-skill`) in `crates/hobel-cli` embedding the canonical `.agents/skills/hobel*` tree so downstream apps outside a Hobel checkout receive the exact skill family matching their installed CLI/rev.
- Document `hobel skill` and `npx skills` install paths in `crates/hobel-cli/README.md` and `README.md`.

## What not to do

- Do **not** spawn a satellite per widget or crate — keep the family capped at 1 hub (`hobel`) + 4 high-signal satellites (`hobel-mobile`, `hobel-fluent`, `hobel-graphics`, `hobel-performance`) to avoid catalog shadowing.
- Do **not** duplicate hub rules inside satellites; satellites state their scope boundary in one line and add only specialist workflows.
- Do **not** put Hobel repo-contributor rules (file-size caps, vendoring patches, `dev` fast-forward policy) inside app-building skills; those stay in `AGENTS.md`.
- Do **not** commit vendor-specific frontmatter (`hooks`, `allowed-tools`, `paths`, `context: fork`) into canonical `.agents/skills/hobel*`.
- Do **not** put LLM-based eval scoring in `scripts/check-local.sh` or PR CI; keep PR checks deterministic and fast (< 5 s).
