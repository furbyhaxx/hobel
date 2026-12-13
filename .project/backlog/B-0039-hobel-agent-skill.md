---
document:
  type: "backlog-item"
  id: "B-0039"
  title: "Ship the hobel skill family (hub + focused hobel-* satellites) with anti-drift CI"
  description: "Author and distribute a complete hobel hub skill paired with focused hobel-* satellite skills (mobile, fluent, graphics, performance) following the rust/rust-* hub-and-satellite architecture, backed by automated drift checks and repo cross-update rules."
  status: "open"
  revision: 2
  created_at: "2026-12-13T20:41:37+01:00"
  updated_at: "2026-12-13T20:48:00+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 2
      reason: "Adopt the proven rust / rust-* hub-and-satellite skill family pattern"
      changes: ["Split specialized workflows into focused hobel-* satellite skills alongside the complete hobel hub skill"]
  kind: "feature"
  priority: "P1"
  scope: [".agents/skills/hobel/**", ".agents/skills/hobel-*/**", ".claude/skills", "scripts/check_skills.py", "scripts/check-local.sh", "AGENTS.md", "README.md", "crates/hobel-cli/src/new.rs"]
---

# Ship the `hobel` skill family (`hobel` hub + `hobel-*` satellites) with anti-drift gates

[PLAN-0017](../plans/0017-hobel-agent-skill/plan.md) owns the execution sequence, hub-and-satellite boundaries, drift validator, and evaluation harness.

## Current behavior

- Hobel ships no `SKILL.md` anywhere in the repository (no `.agents/skills/` or `.claude/skills/`).
- `README.md` ("Use it with your agent", lines 69–74) tells users to hand an agent the entire repository and point it at `examples/hello` and `crates/hobel/README.md`.
- App-building knowledge is spread across `README.md`, `ARCHITECTURE.md`, `PLAN.md`, `ANDROID.md`, `IOS.md`, `WEB.md`, `crates/hobel/README.md`, `crates/hobel-kit/README.md`, `crates/hobel-fluent/README.md`, `crates/hobel-cli/README.md`, and 30+ examples.
- Agents building new Hobel apps routinely miss non-obvious invariants: aligning all `[patch.crates-io]` pins at one rev, mounting overlays via `hobel_kit::root`, calling `Tx::live_only()` / `Cx::layout_size` for 120 Hz scroll/gestures, starting slow work in `on_ready`, separating `Cx::safe_area()` from `Cx::keyboard_inset()`, returning immediately from `hobel::android_main!`, keeping `std::fs` out of web-shared code, and verifying UI visually with headless `hobel screenshot` / `--snap` / `--tree` / `HOBEL_PAINT_KEEP_STRICT=1`.
- Neither `scripts/check-local.sh`, `.github/workflows/`, nor `AGENTS.md` checks that bundled skills stay synchronized when CLI flags, `Hobel.toml` keys, `[patch.crates-io]` entries, or public Hobel/Kit/Fluent APIs change.

## Target behavior

1. **Hub-and-satellite skill family** under `.agents/skills/` (modeled on the proven `rust` + `rust-performance`/`rust-storage`/`rust-port`/`rust-openapi-utoipa` pattern, with `.claude/skills -> ../.agents/skills` symlink so every major harness discovers one canonical source of truth):
   - **`hobel` (the complete primary hub skill)**: Everything an agent needs to scaffold, architect, style, build, test, and visually verify a polished, performant cross-platform Hobel app (`hobel` + `hobel-kit` + `hobel-cli` + desktop/mobile/web basics + headless verification + gotchas + `references/`), explicitly sitting on top of the `rust` skill and routing deep specialties to its sibling `hobel-*` satellites.
   - **Focused `hobel-*` satellite skills (4 targeted specialties, zero overlap with the hub):**
     - **`hobel-mobile`**: Deep Android, iOS, and Wear OS mobile craft — `Hobel.toml` mobile capabilities, `Scaffold`/`NavigationBar`/`BottomSheet`/`PullToRefresh`/`SwipeActionRow`/`WearScaffold`, `Navigator` + predictive back + edge swipe, safe area vs `WindowInsetsAnimation` keyboard avoidance, touch targets/haptics/IME, native mobile APIs (SAF pickers, Camera2/capture, AAudio/`MediaControls`, Keystore, biometrics, location, share, Custom Tabs OAuth, Direct Boot alarms, home widgets, app shortcuts, `JobScheduler`), APK/AAB/AAR & iOS `.app`/`.ipa`/XCFramework packaging, and honest current platform limits.
     - **`hobel-fluent`**: Building polished Fluent 2 desktop/productivity apps with `crates/hobel-fluent` — `FluentTheme`/`FluentScope`/`FluentDensity`/`FluentElevation`, `TitleBar`, `NavigationView`, `MenuBar`/`CommandBar`/`Ribbon`, `DataGrid`/`Table`, `CalendarView`/`TimePicker`/`ColorPicker`, `Toaster`/`TeachingTip`/`Flyout`, Windows Mica/Acrylic, and forced-colors/contrast verification.
     - **`hobel-graphics`**: Custom GPU effects, shaders, lighting, canvas, and media surfaces — `Compositor<S>` + `El::effect`, `hobel-fx` (glow, pulse, aurora, liquid metal, mesh gradients), `hobel-light` (2D SDF GI/glass), custom WGSL `El::shader`, vector `Shape`/`Path`/SVG `canvas`, `NativeSurface` / `Player` / `CameraStream`, and `hobel-ref` differential verification.
     - **`hobel-performance`**: Hobel-specific profiling and optimization passes (complementary to `rust-performance`) — `hobel audit --strict`, `HOBEL_PAINT_KEEP_STRICT=1`, `scripts/motion-audit`, `--trace` / `--strip` / `--profile perf` paired medians, `Live<T>` / `Tx::live_only()` / `Cx::layout_size` / `memo` / `Tracked<T>` / `virtual_rows` conversions, `on_ready` + `tx.instant()` + `CpuFirst` cold-start tuning, zero idle GPU submissions, bounded pixel caches, and Android TBDR / `PipelineCache` / `VK_KHR_incremental_present` tuning.
2. **Mechanical anti-drift gates & repo rules**:
   - `scripts/check_skills.py` (stdlib-only Python 3.11+, wired into `scripts/check-local.sh` and CI) checking: Agent Skills spec conformance across every `.agents/skills/hobel*` skill, portable frontmatter, line budgets, one-level `references/` integrity, zero orphan files, `.claude/skills` symlink parity, public-repo hygiene, **semantic overlap / boundary sanity** across `hobel` and `hobel-*`, **live repo cross-checks** (`[patch.crates-io]` vs root `Cargo.toml`, `hobel <cmd>` vs `crates/hobel-cli/src/args/mod.rs`, `Hobel.toml` keys vs `crates/hobel-cli/src/config/parse.rs`, cited repo paths), and **compile-checked Rust snippets** so examples never silently rot.
   - Repo `AGENTS.md` (root + `crates/hobel/AGENTS.md`, `crates/hobel-kit/AGENTS.md`, `crates/hobel-fluent/AGENTS.md`, `crates/hobel-cli/AGENTS.md`) cross-update rules requiring matching skill updates in the same PR.
   - Trigger evaluation (`triggers.json`, covering hub vs satellite disambiguation + near-miss negatives) and baseline with/without app-build evals (`evals.json`).
   - Distribution ergonomics: `README.md` install guidance and optional `hobel skill install` / `hobel create --with-skill` integration.

## Why it matters

Models do not know Hobel's APIs from pretraining. A single complete `hobel` hub skill handles 80% of day-to-day Hobel app work cleanly without bloating context, while focused `hobel-*` satellites give deep, sharp playbooks for mobile/Android, Fluent 2 desktop apps, GPU effects/compositors, and 120 Hz performance passes — matching the proven `rust` + `rust-*` model while preventing library sprawl and silent drift via CI.
