---
document:
  type: "backlog-item"
  id: "B-0039"
  title: "Ship a portable, drift-guarded hobel agent skill with platform UX/UI playbooks and CI validation"
  description: "Author and distribute a canonical hobel Agent Skill covering cross-platform app architecture, polished per-platform UI/UX, performance invariants, and headless verification, backed by automated drift checks and repo cross-update rules."
  status: "open"
  revision: 1
  created_at: "2026-12-13T20:41:37+01:00"
  updated_at: "2026-12-13T20:41:37+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Created from agent-skills best-practices research to ship a canonical hobel skill with drift protection"
      changes: ["Created B-0039 linked to PLAN-0017"]
  kind: "feature"
  priority: "P1"
  scope: [".agents/skills/hobel/**", ".claude/skills", "scripts/check_skills.py", "scripts/check-local.sh", "AGENTS.md", "README.md", "crates/hobel-cli/src/new.rs"]
---

# Ship the canonical `hobel` agent skill with anti-drift gates

[PLAN-0017](../plans/0017-hobel-agent-skill/plan.md) owns the execution sequence, architecture, drift validator, and evaluation harness.

## Current behavior

- Hobel has no `SKILL.md` anywhere in the repository (no `.agents/skills/` or `.claude/skills/`).
- `README.md` ("Use it with your agent", lines 69–74) tells users to hand an agent the entire repository and point it at `examples/hello` and `crates/hobel/README.md`.
- Knowledge required to build a polished, fast, idiomatic cross-platform Hobel app is scattered across `README.md`, `ARCHITECTURE.md`, `PLAN.md`, `ANDROID.md`, `IOS.md`, `WEB.md`, `crates/hobel/README.md`, `crates/hobel-kit/README.md`, `crates/hobel-fluent/README.md`, `crates/hobel-cli/README.md`, and 30+ examples.
- Agents building new Hobel apps from scratch frequently miss non-obvious invariants: copying all `[patch.crates-io]` pins at one rev, using `hobel-kit::root` for overlays, calling `Tx::live_only()` / `Cx::layout_size` for 120 Hz scroll/gestures, keeping slow work in `on_ready` and off the frame loop, respecting `Cx::safe_area()` vs `Cx::keyboard_inset()`, returning immediately from `hobel::android_main!`, avoiding `std::fs` in web-shared code, and verifying UI visually with headless `hobel screenshot` / `--snap` / `--tree` / `HOBEL_PAINT_KEEP_STRICT=1`.
- Neither `scripts/check-local.sh`, `.github/workflows/`, nor `AGENTS.md` enforces that an agent skill stays in sync when CLI flags, `Hobel.toml` keys, `[patch.crates-io]` entries, or public Hobel/Kit APIs change.

## Target behavior

1. **Canonical portable skill tree** at `.agents/skills/hobel/` (plus `.claude/skills -> ../.agents/skills` symlink so Claude Code, Codex, OpenCode, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, and Copilot all discover one source of truth), following the Agent Skills open specification (`name` + `description` portable frontmatter only, `< 500` line router `SKILL.md`, one-level-deep `references/` loaded on explicit conditions, no vendor-only frontmatter).
2. **Complete, opinionated app-building coverage** structured via progressive disclosure:
   - Router `SKILL.md`: decision workflow (scaffold -> state & architecture -> design system & layout -> platform polish -> performance & a11y gates -> headless/live verification), high-signal gotchas, and conditional links to `references/`.
   - Focused `references/` modules (1 level deep, explicit load triggers):
     - `references/setup-and-cli.md` (`hobel create`, `Hobel.toml`, `[patch.crates-io]` pins, `hobel run`/`build`/`check`/`audit`/`doctor`).
     - `references/core-architecture.md` (plain `S`, keyed `El`, `Tx`/`Cx`, `Live<T>`, `memo`/`Tracked`, `virtual_rows`, `hobel::machine`, `Latest<T>`, `task::spawn`, zero-idle & zero-frame-I/O rules).
     - `references/ui-ux-craft.md` (design systems `Kit` / `Kit::from_palette` / `hobel-fluent`, spacing/typography/elevation/contrast, `hobel-kit` component selection & `hobel_kit::root` overlays, springs & `Scene` layout/presence/`matched` transitions, `hobel-fx`/`hobel-light`, reduced motion, accessibility/RTL/i18n).
     - `references/platform-desktop.md` (macOS/Windows/Linux windows, `SplitView`/`Sidebar`/`Titlebar`, native menus/trays/shortcuts, `SystemMaterial` glass/Mica/Wayland blur, drag-out/drop-files, overlays/layer-shell).
     - `references/platform-mobile.md` (Android & iOS: `Scaffold`/`NavigationBar`/`BottomSheet`/`PullToRefresh`/`SwipeActionRow`/`WearScaffold`, `safe_area` vs `keyboard_inset`, predictive back, haptics, `android_main!` immediate return, permissions/SAF/Keystore/alarms/widgets/shortcuts, current iOS/Android limits).
     - `references/platform-web.md` (`wasm32`, `CpuFirst`, `web-build.sh`/`hobel run -d web`, no `std::fs`, `dev_state`, DOM a11y mirror, WebGPU/WebGL2 caveats).
     - `references/verification.md` (`hobel screenshot`, `--snap`/`--tree`/`--script`/`--trace`/`--strip`/`--video`, `hobel run --mobile`, `hobel inspect`, `TestApp::{phone,tablet,watch}` + `a11y_issues`, `hobel audit`, `HOBEL_PAINT_KEEP_STRICT=1`).
3. **Mechanical anti-drift gates & repo rules**:
   - `scripts/check_skills.py` (stdlib-only Python 3.11+, wired into `scripts/check-local.sh` and CI) checking: YAML frontmatter schema, `name == dir`, description budget/trigger rules, `SKILL.md` line budget (`<= 500`), one-level reference link integrity, zero secrets/machine paths, symlink parity, **live repo cross-checks** (CLI commands/flags against `crates/hobel-cli`, `Hobel.toml` keys against `crates/hobel-cli/src/config/`, `[patch.crates-io]` crate list against root `Cargo.toml`, and referenced crate/example/module paths existing in the repo), plus **compile-checked Rust snippets** (or `cargo test` doc-example smoke test) so code samples never silently rot.
   - Repo `AGENTS.md` (root + `crates/hobel/AGENTS.md`, `crates/hobel-kit/AGENTS.md`, `crates/hobel-fluent/AGENTS.md`, `crates/hobel-cli/AGENTS.md`) cross-update rules requiring skill updates in the same PR whenever public APIs, CLI commands, `Hobel.toml`, `[patch.crates-io]`, or platform capabilities change.
   - `evals/evals.json` trigger suite (~20 positive + near-miss negative queries) and baseline vs with-skill output eval cases (desktop, Android mobile, web, and rich AI/editor app) with recorded baseline results.
   - Distribution polish: README install instructions (`npx skills` / git repo / `.agents/skills/hobel`) and optional `hobel create` integration so newly scaffolded user apps can carry or link the skill.

## Why it matters

Hobel is a pre-1.0 framework that models do not know from pretraining. Without a lean, verified, drift-proof skill, coding agents guess SwiftUI/Flutter/HTML APIs, break `[patch.crates-io]` pins, violate Hobel's frame-loop performance rules, and miss platform polish. With a canonical skill + mechanical anti-drift CI, any agent on any harness can ship fast, cohesive, visually verified Hobel apps on the first try.
