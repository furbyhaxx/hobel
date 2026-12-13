---
document:
  type: "plan"
  id: "PLAN-0017"
  title: "Author, validate, and drift-guard the canonical hobel Agent Skill"
  description: "Build the portable .agents/skills/hobel skill with progressive-disclosure UI/UX and platform references, compile-checked snippets, automated anti-drift CI checks, AGENTS.md cross-update rules, and baseline with/without evaluations."
  status: "draft"
  revision: 1
  created_at: "2026-12-13T20:41:37+01:00"
  updated_at: "2026-12-13T20:41:37+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Initial executable resolution plan for B-0039 grounded in Agent Skills spec and 2026 authoring/CI best practices"
      changes: ["Created PLAN-0017 with 5 slices covering skill authoring, anti-drift validator, repo rules, evals, and distribution"]
---

# Author, validate, and drift-guard the canonical `hobel` Agent Skill

Resolves [B-0039](../../backlog/B-0039-hobel-agent-skill.md).

## Outcome

Any coding agent (OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, GitHub Copilot) can load a single portable `hobel` skill from `.agents/skills/hobel/` and immediately build fast, accessible, visually verified Hobel applications with platform-appropriate UI and UX across Desktop (macOS/Windows/Linux), Mobile (Android/iOS/Wear OS), and Web (`wasm32`). Every factual claim in the skill (CLI flags, `Hobel.toml` schema, `[patch.crates-io]` list, symbol/module names, paths, and Rust code snippets) is mechanically checked in `scripts/check-local.sh` and CI so the skill cannot silently drift as Hobel evolves.

## Progress

- **Done** — Researched Agent Skills spec (`agentskills.io`), cross-harness portability matrix (`/mnt/shared/.agents/knowledge-base/agent-skills/ARTICLE.md`), 2026 skill-CI drift patterns, and audited Hobel's existing docs/CLI/check scripts.
- **Now** — Slice 1: Create canonical `.agents/skills/hobel/` router + `.claude/skills` symlink + focused `references/` modules.
- **Next** — Slice 2: Build `scripts/check_skills.py` (spec + link + anti-drift cross-checks + Rust snippet compile check) and wire into `scripts/check-local.sh` and CI.
- **Later** — Slice 3: Add `AGENTS.md` cross-update rules & docs; Slice 4: Build trigger + with/without baseline eval suite and tune description/body; Slice 5: Add distribution docs and `hobel create` skill scaffolding option.

## Design principles (grounded in 2026 Agent Skills evidence)

1. **Portable subset only in `SKILL.md` frontmatter:** `name`, `description`, `license`, `compatibility`, and string-only `metadata` (`owner`, `last_verified`, `hobel_surface_version`). No vendor-only frontmatter (`allowed-tools`, `hooks`, `paths`, `context`, `model`) in the canonical file so it works cleanly across all 9+ harnesses.
2. **One canonical tree, zero duplicated prose:** Canonical files live at `.agents/skills/hobel/`. Symlink `.claude/skills -> ../.agents/skills` so Claude Code reads the exact same files without divergence. Never duplicate `AGENTS.md` repo-contributor rules inside the app-authoring skill.
3. **Router + one-level progressive disclosure:**
   - Keep `SKILL.md` **under 350–450 lines** (hard CI cap 500 lines) acting as an end-to-end **workflow router + gotchas + verification gate**, not an encyclopedia.
   - Split deep topics into flat `references/*.md` files (max depth 1 — no `references/a.md -> references/b.md` chains) and state explicit **when-to-read** load conditions in `SKILL.md`.
4. **Description is the routing surface:** <= 1,024 chars (aim for 350–600 chars so it survives Codex 2% / Claude 1,536-char truncation cleanly), concrete user intents + triggers ("building, styling, optimizing, or porting a Rust UI app with Hobel, hobel-kit, hobel-fluent, or Hobel.toml across desktop, Android, iOS, or WebAssembly"), and explicit negative boundaries (not for modifying Hobel's own compiler/vendor internals, which belong to repo `AGENTS.md`).
5. **Calibrate control to fragility:** Rigid exact commands for fragile steps (`[patch.crates-io]` alignment, `hobel check --pins-only`, `hobel audit`, `HOBEL_PAINT_KEEP_STRICT=1`, `hobel screenshot`); principles + minimal runnable examples for creative UI/UX layout and theming. Explain *why* behind each rule.
6. **Mechanically enforce anti-drift:** Prose reminders alone rot. Every volatile fact in the skill must either (a) be checked mechanically by `scripts/check_skills.py` against live repo sources, or (b) point the agent to the authoritative command (`hobel check`, `hobel audit`, `hobel build --help`, `cargo doc`).

## Current behavior and entry points

| Area | Current files |
| --- | --- |
| Framework & component docs | `README.md`, `crates/hobel/README.md`, `crates/hobel-kit/README.md`, `crates/hobel-fluent/README.md`, `crates/hobel-cli/README.md` |
| Platform guides | `ANDROID.md`, `IOS.md`, `WEB.md` |
| Authoritative sources for drift checks | `Cargo.toml` (`[patch.crates-io]`), `crates/hobel-cli/src/args/mod.rs`, `crates/hobel-cli/src/config/parse.rs`, `crates/hobel/src/lib.rs`, `crates/hobel-kit/src/lib.rs`, `crates/hobel-fluent/src/lib.rs`, `examples/README.md` |
| Local & CI check gates | `scripts/check-local.sh`, `scripts/check_artifacts.py`, `scripts/check_hobel_pins.py`, `.github/workflows/file-size.yml`, `.github/workflows/check.yml` |
| Repo agent rules | `AGENTS.md`, `crates/hobel/AGENTS.md`, `crates/hobel-kit/AGENTS.md`, `crates/hobel-fluent/AGENTS.md`, `crates/hobel-cli/AGENTS.md` |
| App scaffolder | `crates/hobel-cli/src/new.rs` |

---

## Slice 1 — Canonical `.agents/skills/hobel/` router and `references/`

**Goal:** Write a tight, high-signal, runnable `hobel` skill covering the full app-building workflow, per-platform UI/UX craft, performance invariants, and verification loop.

**Writable paths:**
- `.agents/skills/hobel/SKILL.md`
- `.agents/skills/hobel/references/setup-and-cli.md`
- `.agents/skills/hobel/references/core-architecture.md`
- `.agents/skills/hobel/references/ui-ux-craft.md`
- `.agents/skills/hobel/references/platform-desktop.md`
- `.agents/skills/hobel/references/platform-mobile.md`
- `.agents/skills/hobel/references/platform-web.md`
- `.agents/skills/hobel/references/verification.md`
- `.claude/skills` (relative symlink `../.agents/skills`)

**Tasks:**
- [ ] Write `.agents/skills/hobel/SKILL.md` (`<= 420` lines, portable frontmatter only: `name: hobel`, `description`, `license: MIT`, `metadata` with `owner` & `last_verified`):
  1. **When to load which reference** (compact routing table with explicit triggers).
  2. **End-to-end build workflow** (6 ordered checkpoints):
     - Step 1: Scaffold or pin (`hobel create`, `[patch.crates-io]` alignment, `hobel check --pins-only`).
     - Step 2: Model plain state `S` + explicit `hobel::machine` state machines + off-UI `task::spawn`/`Latest<T>` work.
     - Step 3: Pick design system & shell per target (custom brand on `Kit` / `Kit::from_palette` vs Windows/desktop productivity on `hobel-fluent`; Desktop `SplitView`/`Sidebar`/`Titlebar` vs Mobile `Scaffold`/`TopAppBar`/`NavigationBar`/`BottomSheet` vs Wear `WearScaffold` vs Web responsive shell).
     - Step 4: Apply UI/UX craft & 120 Hz motion (`Spring` presets, `Live<T>` + `Tx::live_only()`, `Cx::layout_size`, `virtual_rows`, `memo`, `hobel_kit::root` for overlays, accessible `role`/`label`, reduced motion, RTL/i18n).
     - Step 5: Enforce performance & launch invariants (slow work in `on_ready`, `tx.instant()` for initial arrivals, zero idle frames, zero file I/O in frame loop, bounded pixel caches, no `std::fs` in web-shared code).
     - Step 6: Verify visually & mechanically (`hobel audit`, `hobel test --headless`, `hobel screenshot -o ... --tree`, `--mobile` / `--script` / `--strip` / `TestApp::a11y_issues`, inspect the rendered PNG before finishing).
  3. **Minimal runnable starter example** (one clean, compiling snippet showing `AppSpec`, keyed `El`, `Kit::for_cx`, `hobel_kit::root`, `Spring`, `on_ready`).
  4. **High-signal Gotchas** (every trap agents actually hit):
     - Cargo does not inherit `[patch.crates-io]` — must copy all 10 patched crates at the exact same URL + `rev`.
     - `Hobel.toml` (capital `H`) rejects unknown keys and lowercase `hobel.toml`.
     - `hobel::android_main!` must return immediately after `App::run()`; never block or call `std::process::exit`.
     - Read `Cx::layout_size` (not full rect) in views so scrolling does not rebuild every frame; call `Tx::live_only()` on live-only handlers.
     - Never add `safe_area()[2] + keyboard_inset()`; take `bottom.max(cx.keyboard_inset())`.
     - Mount all `hobel-kit` overlays via `hobel_kit::root(body, layer)` or they clip and mis-order hit testing.
     - Never construct struct literals with invented fields on builder-extended types (`AppSpec`, `Env`, `Elevation`, `PaletteSeed`, `OverlaySpec`, `TextStyle`, `RunOptions`, `ScrollSpec`, `Span`, `ByteFrame`, `SurfaceDraw`, `LayerSpec`).
     - Keep markdown/flex nesting shallow on `wasm32`, iOS, and Android (no Taffy stack continuation).
- [ ] Write each of the 7 focused `references/*.md` modules (keep each concise, scannable, example-backed, zero cross-chains between reference files):
  - `references/setup-and-cli.md`: `hobel create`, `Hobel.toml` schema, flavors, `--define`, `[patch.crates-io]` sync & `hobel check`, `hobel run`/`build`/`doctor`/`audit`/`screenshot`/`inspect`.
  - `references/core-architecture.md`: `AppSpec`, `El` constructors & Taffy defaults (`flex-shrink: 0`, `border-box`), keys, `Tx`/`Cx`, `Live<T>`, `Tracked<T>`/`memo`, `virtual_rows`/`virtual_list`, `hobel::machine`, `Latest<T>`, `task::spawn`/`serve`, `AppDirs`/`Prefs`, `Credentials`.
  - `references/ui-ux-craft.md`: Choosing `Kit` vs `Kit::from_palette` vs `hobel-fluent`; typography, spacing, elevation, contrast, forced-colors; complete component selection map (`hobel-kit` controls, overlays, `Markdown`/`Mermaid`/`Math`/`CodeEditor`/`DiffView`/`Tree`/`Table`/`Chart`); motion choreography (`Spring`, `Scene`, `Transition`, `El::matched`, `GrowTrack`, reduced motion); `hobel-fx` & `hobel-light` via `Compositor`; accessibility (`role`/`label`/`LiveRegion`, >=44 pt touch targets, `Kit::for_cx`); `hobel-i18n` & RTL (`El::dir`, logical padding).
  - `references/platform-desktop.md`: Multi-window `run_windows`, `WindowTitlebar`, `SplitView`/`SplitPane`/`Sidebar`/`TabStrip`, native menus, system trays, global shortcuts, `SystemMaterial` (macOS Glass/Popover/Sidebar, Windows Mica/Acrylic, Wayland blur), `OverlaySpec` (non-activating `NSPanel`/layer-shell), `drag_out`/`on_drop_files`, native file/message dialogs.
  - `references/platform-mobile.md`: Android & iOS lifecycle (`android_main!`, `on_visibility`/`on_focus`/`on_rest`/`on_memory_warning`), `Scaffold`/`TopAppBar`/`NavigationBar`/`BottomSheet`/`PullToRefresh`/`SwipeActionRow`/`FloatingActionButton`/`ListTile`/`WearScaffold`, `Navigator` + predictive back + edge swipe, `safe_area` vs `keyboard_inset`, `InputMode`/IME/haptics, Android capabilities (SAF pickers, camera, audio/video, `MediaControls`, notifications, Keystore, biometrics, location, connectivity, share, Custom Tabs OAuth, alarms, home widgets, app shortcuts, `JobScheduler`), and explicit honest limits (no `PlatformView` WebView/Maps yet, no `armeabi-v7a`, no Android Autofill/FCM yet, iOS media/notify stubbed).
  - `references/platform-web.md`: `wasm32` setup (`wasm-bindgen-cli` version match), `hobel run -d web`, `scripts/web-build.sh`, `CpuFirst`, `App::dev_state`, avoiding `std::fs`/`PathBuf`, canvas mounting (`App::canvas_id`), DOM a11y mirror, WebGPU/WebGL2 caveats.
  - `references/verification.md`: Headless verification ladder (`hobel screenshot`, `--snap`, `--tree`, `--script`, `--trace`, `--strip`, `--video`, `--html`), desktop mobile preview (`hobel run --mobile=phone|tablet|watch` + `F8`), live desktop inspector (`HOBEL_INSPECT=1` + `hobel inspect`), in-process `TestApp::{phone,tablet,watch}` + `a11y_issues`, `hobel audit --strict`, `hobel test --headless`, `HOBEL_PAINT_KEEP_STRICT=1`, `scripts/motion-audit`.
- [ ] Create relative symlink `.claude/skills -> ../.agents/skills`.

**Done when:** Every file exists, `.claude/skills/hobel/SKILL.md` resolves to `.agents/skills/hobel/SKILL.md`, `SKILL.md` is `<= 450` lines, and every workflow step points to real commands and APIs.

---

## Slice 2 — Automated skill validator & anti-drift CI (`scripts/check_skills.py`)

**Goal:** Make skill drift fail fast locally and in CI with zero third-party Python dependencies.

**Writable paths:**
- `scripts/check_skills.py`
- `scripts/check_skills_tests.py`
- `scripts/check-local.sh`
- `.github/workflows/file-size.yml` (add fast skill check step alongside `file-size.sh`, or dedicated fast step in existing PR workflow)
- `crates/hobel-kit/tests/skill_snippets.rs` (or `crates/hobel/tests/` smoke test compiling tagged skill snippets)

**Tasks:**
- [ ] Implement `scripts/check_skills.py` (Python 3.11+ stdlib only, matching `scripts/check_artifacts.py` style):
  1. **Spec & portability gate (hard fail):**
     - Discover `.agents/skills/*/SKILL.md` and verify `.claude/skills` symlink points to `../.agents/skills`.
     - Parse YAML frontmatter; require `name` (1–64 chars, `^[a-z0-9]+(-[a-z0-9]+)*$`, equals parent directory name) and `description` (1–1,024 chars, includes concrete trigger condition).
     - Reject non-portable vendor frontmatter keys (`allowed-tools`, `hooks`, `paths`, `globs`, `context`, `model`, `effort`, `user-invocable`, `alwaysApply`) in canonical `.agents/skills/`.
     - Enforce `SKILL.md` line budget (`<= 500` lines; warn `> 450`), allowed top-level subdirs (`references/`, `scripts/`, `assets/`, `evals/`), no orphan unlinked files under `references/`, and one-level reference depth (files inside `references/` must not link to other `references/` files).
  2. **Security & hygiene gate (hard fail):**
     - Reject absolute host paths (macOS/Linux home/temp paths, Windows drive letters), tailnet hostnames (except `host.example.ts.net`), session IDs, secrets, and unreviewed `curl|sh` / `chmod 777` patterns (same hygiene rules as `scripts/check-local.sh`).
  3. **Hobel anti-drift cross-checks (hard fail):**
     - Parse `[patch.crates-io]` keys from root `Cargo.toml` and verify every patched crate is listed identically in the skill's `setup-and-cli.md` patch block (zero missing, zero stale).
     - Parse top-level `hobel` CLI subcommands from `crates/hobel-cli/src/args/mod.rs` and verify every `hobel <cmd>` invocation documented in the skill exists, and no primary subcommand is silently dropped without updating the skill.
     - Parse `Hobel.toml` section/capability keys from `crates/hobel-cli/src/config/parse.rs` and verify documented `Hobel.toml` keys in the skill match real parser keys.
     - Verify every repo-relative path cited in the skill (e.g. `examples/hello`, `ANDROID.md`, `scripts/web-build.sh`, `crates/hobel-kit`) exists on disk.
     - Verify every `hobel::` / `hobel_kit::` / `hobel_fluent::` type/module symbol tagged in the skill's checked symbol manifest (or extracted from fenced `rust` blocks) still compiles.
- [ ] Add a lightweight Rust snippet compile check (either `scripts/check_skills.py --compile` invoking `rustc`/doc-test harness or a `cargo test` integration test reading fenced `rust` blocks marked `hobel-skill-check` from `.agents/skills/hobel/`) so API signature renames immediately break the test.
- [ ] Add unit tests in `scripts/check_skills_tests.py` covering: bad frontmatter, name/dir mismatch, vendor key rejection, broken relative link, nested reference chain, missing `[patch.crates-io]` entry, unknown `hobel <cmd>`, and stale path.
- [ ] Wire `python3 scripts/check_skills.py .` into `scripts/check-local.sh` (right next to `dot-project artifacts`) and into `.github/workflows/file-size.yml` (runs in seconds on every PR and push to `dev`).

**Tests:**
- `python3 -m unittest scripts/check_skills_tests.py`
- `python3 scripts/check_skills.py .`
- `bash scripts/check-local.sh`

**Done when:** Mutating a `[patch.crates-io]` entry, renaming a CLI subcommand, deleting a referenced file, or breaking a skill Rust snippet causes `scripts/check_skills.py` / tests to fail with an exact file:line diagnostic.

---

## Slice 3 — Repo anti-drift rules (`AGENTS.md`) & documentation updates

**Goal:** Ensure every contributor and coding agent modifying Hobel knows when and how to update `.agents/skills/hobel/` in the same commit.

**Writable paths:**
- `AGENTS.md`
- `crates/hobel/AGENTS.md`
- `crates/hobel-kit/AGENTS.md`
- `crates/hobel-fluent/AGENTS.md`
- `crates/hobel-cli/AGENTS.md`
- `README.md`

**Tasks:**
- [ ] Add an explicit **Agent Skill (`hobel`)** cross-update rule to root `AGENTS.md` under `## Changes` and `## Commands`:
  - Changing public APIs (`hobel`, `hobel-kit`, `hobel-fluent`, `hobel-motion`), `Hobel.toml` schema, `hobel-cli` commands/flags, `[patch.crates-io]` list, platform capabilities/limits, or headless tooling flags -> update `.agents/skills/hobel/` in the same PR and run `python3 scripts/check_skills.py .`.
  - Never edit `.claude/skills` directly (it is a symlink to `.agents/skills`).
- [ ] Add concise one-line skill cross-update bullets to `crates/hobel/AGENTS.md`, `crates/hobel-kit/AGENTS.md`, `crates/hobel-fluent/AGENTS.md`, and `crates/hobel-cli/AGENTS.md` under their existing `Invariants & cross-updates` sections.
- [ ] Update `README.md` ("Use it with your agent") to document the bundled `.agents/skills/hobel/` skill (how to use it directly from a checkout or install it across OpenCode, Claude Code, Codex, Cursor, and `npx skills`).

**Done when:** Every crate `AGENTS.md` covering user-facing APIs points at `.agents/skills/hobel/` and `python3 scripts/check_skills.py .` passes cleanly.

---

## Slice 4 — Trigger optimization & baseline with/without skill evaluation

**Goal:** Prove the skill actually improves agent output over a no-skill baseline and triggers accurately without false positives.

**Writable paths:**
- `.agents/skills/hobel/evals/evals.json`
- `.agents/skills/hobel/evals/triggers.json`
- `evidence/` inside this plan directory (created during Slice 4 for transient eval transcripts & benchmark summary; deleted when `PLAN-0017` closes)

**Tasks:**
- [ ] Author `.agents/skills/hobel/evals/triggers.json` with 20 realistic queries split 60/40 train/validation:
  - 10 `should_trigger: true` (varied phrasing: building a new desktop+Android Rust UI app with Hobel, fixing 120 Hz scroll jank in a Hobel app, adding a `BottomSheet` and safe areas in `hobel-kit`, setting up `Hobel.toml` and `[patch.crates-io]` pins, building a Fluent 2 Windows app with `hobel-fluent`, verifying a UI headlessly with `hobel screenshot`).
  - 10 `should_trigger: false` near-misses (building a Flutter or Tauri app, writing a pure-Rust CLI with no UI, modifying Hobel's own `vendor/wgpu-hal.patch` or compiler internals, editing a React/Tailwind web app, diagnosing an unrelated Cargo workspace bug).
- [ ] Author `.agents/skills/hobel/evals/evals.json` with 4 realistic end-to-end app-building prompts:
  1. **Desktop productivity app** (`hobel-kit` or `hobel-fluent` `SplitView` + `Sidebar` + `Table`/`Markdown` + overlay `Dialog`/`Menu` + headless `--snap`/`--tree` verification).
  2. **Android mobile app** (`Scaffold` + `TopAppBar` + `NavigationBar` + `BottomSheet` + `PullToRefresh` + `safe_area`/`keyboard_inset` + `android_main!` + `TestApp::phone` + `a11y_issues`).
  3. **High-craft 120 Hz interactive surface** (`Live<T>` + `Tx::live_only()` + `Spring` + `El::matched` + `virtual_rows` + `hobel audit --strict` clean).
  4. **Cross-platform Desktop + Web app** (`Hobel.toml`, no `std::fs`, `Latest<T>` / `on_ready`, `cargo check-wasm` clean).
- [ ] Run each eval prompt **without** the skill (baseline) and **with** the skill, grade objective assertions (compiles, `hobel check --pins-only`, `hobel audit --strict`, `HOBEL_PAINT_KEEP_STRICT=1` tests pass, `a11y_issues` empty, visual PNG rendered and inspected), record deltas in `evidence/benchmark.json`, and prune/tighten any instruction that caused wasted tool calls or regressions.
- [ ] Run the trigger train/validation loop (up to 3–5 iterations) and lock the `description` with the highest validation pass rate.

**Done when:** Validation trigger accuracy >= 90% with zero obvious near-miss false triggers, and `with_skill` beats `without_skill` on compilation, `hobel audit`, a11y, and visual polish without regressions.

---

## Slice 5 — Distribution & `hobel create` ergonomics (sparse)

- Optionally add a `--with-skill` flag (or default template pointer) to `hobel create` (`crates/hobel-cli/src/new.rs`) or a `hobel skill install [--dir .agents/skills/hobel]` subcommand that emits the embedded skill into a downstream app repo with a pinned Hobel rev check, so downstream users outside a Hobel checkout get the exact skill matching their installed `hobel-cli` version.
- Document `hobel skill` / `npx skills` usage in `crates/hobel-cli/README.md` and `README.md`.

## What not to do

- Do **not** dump all of `crates/hobel/README.md`, `ANDROID.md`, `IOS.md`, `WEB.md`, and `ARCHITECTURE.md` verbatim into `SKILL.md`; keep `SKILL.md` a lean workflow router (`<= 450` lines) with conditional `references/`.
- Do **not** put Hobel framework-contributor rules (file-size caps, vendoring patches, `dev` fast-forward rules) into the app-building skill; those belong in repo `AGENTS.md`.
- Do **not** commit vendor-specific frontmatter (`hooks`, `allowed-tools`, `paths`, `context: fork`) into `.agents/skills/hobel/SKILL.md`.
- Do **not** put LLM-based eval scoring in `scripts/check-local.sh` or PR CI; keep PR checks 100% deterministic and fast (< 5 s), and run behavioral evals manually or on a schedule.
- Do **not** ship unverified Rust snippets or claims without a baseline with/without run.
