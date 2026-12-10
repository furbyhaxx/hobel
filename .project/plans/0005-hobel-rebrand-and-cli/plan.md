---
document:
  type: "plan"
  id: "PLAN-0005"
  title: "Rebrand Rune to Hobel, logo identity, and Flutter-style CLI with Hobel.toml"
  description: "Full workspace rename from rune to hobel, Swiss-red Holzhobel logo assets, and verb-first hobel / cargo-hobel CLI driven by Hobel.toml."
  status: "published"
  revision: 5
  created_at: "2026-12-10T11:12:36+01:00"
  updated_at: "2026-12-10T13:05:00+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 5
      reason: "Complete Slice 3 (Hobel.toml + cargo metadata) and Slice 4 (verb-first hobel / cargo-hobel CLI)"
      changes: ["Implemented Hobel.toml schema, cargo metadata engine, cargo-hobel binary, built-in web dev server, and all 14 verb-first commands"]
---

# PLAN-0005 — Hobel Rebrand, Logo Identity, and Flutter-Style CLI

## Settled Decisions

- **Brand & crate names:** `hobel` and `hobel-*` across the entire workspace (`crates/procwatch` and `tools/ratex-math-wasm` keep their neutral names).
- **Upstream:** drop the `upstream` git remote (`anomalyco/rune`); clean break.
- **Default repository URL:** `https://github.com/furbyhaxx/hobel` (used by `hobel create` and docs).
- **Binaries:** `hobel` and `cargo-hobel` shipped together from `crates/hobel-cli`, plus `[package.metadata.binstall]`.
- **Config file:** `Hobel.toml` (capital `H`) is the single project config file. Drop `rune.toml` and `[package.metadata.rune.*]`.
- **Profile & env prefix:** `[profile.hobel-hot]`, `HOBEL_*` environment variables, `window.__hobelDevSave` web hook.
- **Platform namespaces:** Android `dev.hobel` (`HobelActivity`, `HobelView`, `dev.hobel.lib_name`, etc.); iOS `ios/HobelView` (`CHobelView`, `HobelView.h`, `HobelHostView`).
- **Logo:** **2B — Nestled Heart (`y=31.5`) + `6.0` px Curl Gap**: Swiss red (`#FF2A2A` on `#0E1014`), solid white equal-height split Holzhobel halves (`plane_top = 31.5`, `plane_bot = 84.5`), fine `2.3` px single-stroke shaving rising along the 46.5° channel into exact tangent circular-arc heart lobes with a `6.0` px gap inner scroll curl, and thick `11` px shaved rail below (`#262D3A` raw left, `#FF2A2A` shaved right). Light, transparent, and monochrome variants derived from the same geometry.
- **Prerequisite branch integration:** rebase `origin/feat/fluent-ui` onto `dev` and fast-forward merge onto `dev` before Slice 0 (resolving `.project/ids.toml` and plan id numbering on rebase, and including `crates/rune-fluent` -> `crates/hobel-fluent` in Slice 1).
- **CLI scope:** full Flutter-style verb-first surface (`create`, `run`, `build`, `install`, `devices`, `emulators`, `logs`, `test`, `check`, `audit`, `doctor`, `clean`, `screenshot`, `completions`).

## Progress

- **Done:** PLAN-0005 locked with logo 2B; `origin/feat/fluent-ui` rebased & merged onto `dev`; Slice 0 (`upstream` remote removed, rename audit complete); Slice 1 (all 27 `crates/hobel*` + `tools/hobel-dev-guard` + workspace `Cargo.toml` + `.cargo/config.toml` renamed); Slice 2 (Android `dev.hobel.*` and iOS `ios/HobelView`); Slice 3 (`Hobel.toml` schema + `cargo metadata` engine); Slice 4 (`hobel` + `cargo-hobel` verb-first CLI with 14 commands, built-in web HTTP server, binstall metadata, and 54 passing tests).
- **Now:** Slice 5 (final 2B logo & brand assets, `site/`, `www/`, and `demo/`).
- **Next:** Slice 6 (scripts, CI workflows, docs, `AGENTS.md`, backlog, changelog) and Slice 7 (full verification gate & plan closeout).

## Current State Inventory

- **Workspace crates (`Cargo.toml`):** 26 `crates/rune*` crates (`rune`, `rune-cli`, `rune-core`, `rune-edit`, `rune-fx`, `rune-gpu`, `rune-highlights`, `rune-i18n`, `rune-icons`, `rune-image`, `rune-kit`, `rune-knobs`, `rune-light`, `rune-mac`, `rune-media`, `rune-mermaid`, `rune-motion`, `rune-notify`, `rune-perf`, `rune-psychoscript`, `rune-ref`, `rune-register`, `rune-spell`, `rune-staging`, `rune-taffy`, `rune-text`), plus `themes/opencode` (`rune-theme-opencode`), `www/app` (`rune-www`), and `tools/rune-dev-guard`.
- **Android host:** `crates/rune/android/` (23 Kotlin files under `dev/rune/Rune*.kt`, `build.gradle.kts`, `AndroidManifest.xml`, `consumer-rules.pro`) + Rust JNI glue in `crates/rune/src/platform/android/`, `crates/rune-media/src/session/android.rs`, `crates/rune-notify/src/android.rs`, `crates/rune/src/clipboard/android.rs`, `crates/rune/src/credentials/android.rs`, plus `scripts/android_app.py` and `scripts/android-manifest.xml`.
- **iOS host:** `ios/RuneView/` (`Package.swift`, `Sources/CRuneView/include/RuneView.h`, `Sources/RuneView/*.swift`, `Tests/RuneViewTests/`), `examples/ios-hello/include/RuneView.h`, `crates/rune/src/platform/ios/ffi.rs`, `scripts/ios-app`, `scripts/ios-lib`.
- **CLI (`crates/rune-cli`):** currently ships only `rune` binary (`args.rs` parses `new`, `dev`, `check`, `doctor`, `android <action>`, `web <action>`, `audit`); `config.rs` parses `Cargo.toml` by hand + `rune.toml [dev]` + `[package.metadata.rune.dev]`; `scripts/mac-app` and `scripts/ios-app` are not wired into the CLI.
- **Brand, site, demo:** `site/src/brand/{pixels.ts,Wordmark.tsx,motion.ts}`, `site/scripts/icons.ts`, `site/public/{favicon.svg,favicon.ico,icon-192.png,icon-512.png,apple-touch-icon.png,og.png}`, `demo/rune.mp4`, `demo/rune-poster.png`, `www/app/`.
- **Scripts & CI:** `scripts/{check_rune_pins.py,check_rune_pins_tests.py,rune-dev,rune-hot,test-rune-dev.py,check-local.sh,android_app.py,ios-app,mac-app,web-build.sh,publish-crates.sh,...}`, `.cargo/config.toml`, `.github/workflows/*.yml`.

## Guardrails (What Not To Do)

- **Do not touch `vendor/*` crate names** (`wgpu-hal`, `naga`, `winit`, `sctk-adwaita`, `parley_engine`, `tiny-skia-path`, `accesskit_*`). Only update comments/scripts that refer to Rune by brand name if needed, and keep `vendor/*.patch` intact so patches still apply cleanly.
- **Do not rewrite git history** (`dev` is fast-forward-only) and do not mutate historical released entries in `CHANGELOG.md` (add a new entry for the Hobel rebrand instead; rename `changelog/unreleased/*` only where appropriate).
- **Do not alter third-party legal notices** in `THIRD_PARTY_NOTICES.md` beyond replacing the project name ("bundled in Hobel").
- **Do not blind-replace lowercase `rune` inside unrelated identifiers or words** (e.g. `prune`, `brunette`, Unicode `rune` if present in lexer/Go syntax highlighting). Use word-boundary, case-preserving, context-aware replacements and inspect diffs on every slice.
- **Keep file-size and folder-shape budgets green** (`scripts/file-size.sh` — max 800 target / 1500 hard cap non-test lines per `.rs` file; split new `hobel-cli` modules cleanly by command).
- **No `unsafe` proliferation** in `hobel-cli` (workspace enforces `deny(unsafe_code)`; keep `unsafe` isolated to leaf OS process-group code in `dev::proc`).

---

## Slice 0 — Remote Cleanup & Rename Verification Harness

**Changes:**
1. Remove the `upstream` git remote (`git remote remove upstream`).
2. Audit all occurrences of `rune` / `Rune` / `RUNE` across the repo to produce an exact exception list (third-party notices, `vendor/`, historical `CHANGELOG.md`, `prune` false matches, syntax-highlighting test fixtures).

**Acceptance:** `git remote -v` has no `upstream`; rename map covers 100% of workspace crates, macros, env vars, and native symbols without false positives.

---

## Slice 1 — Core Workspace & Rust Crate Rename

**Changes:**
1. `git mv` all 26 `crates/rune*` directories to `crates/hobel*` and `tools/rune-dev-guard` to `tools/hobel-dev-guard`.
2. Update root `Cargo.toml` (`members`, `default-members`, `exclude`, `[workspace.dependencies]`, `[profile.hobel-hot]`), all member `Cargo.toml` files (`name`, deps, features like `hobel/hot`, `hobel-kit/markdown`, `hobel-theme-opencode`, `hobel-www`), and `.cargo/config.toml` aliases.
3. Rename Rust code references across `crates/`, `themes/`, `examples/`, `www/`, `tools/`:
   - Crate & module paths: `rune::` -> `hobel::`, `rune_*::` -> `hobel_*::`, `extern crate rune` -> `hobel`.
   - Public types/macros/symbols carrying the brand name (audit `Rune*` structs/traits/macros across crates and rename consistently to `Hobel*`).
   - Environment variables: `RUNE_*` -> `HOBEL_*` (e.g. `HOBEL_PAINT_KEEP_STRICT`, `HOBEL_ALLOW_NO_GPU`, `HOBEL_GPU_BACKEND`, `HOBEL_PERF`, `HOBEL_DX`, `HOBEL_READY_DIR`, etc.).
   - Web JS interop hooks (`__runeDevSave` -> `__hobelDevSave`) and app-dir/prefs identifiers where `rune` is the framework namespace.
   - Update `crates/hobel/build.rs` and `crates/hobel-cli/build.rs` env keys (`HOBEL_BUILD_REV`, `HOBEL_DEFAULT_REV`, `HOBEL_DEFAULT_PATCHES`, `HOBEL_CLI_REV`).
4. Regenerate `Cargo.lock` with `cargo generate-lockfile` / `cargo check`.

**Acceptance:** `cargo check --workspace --all-targets` and `cargo check-wasm` compile cleanly with zero errors.

---

## Slice 2 — Native Platform Hosts (Android & iOS)

**Changes:**
1. **Android (`crates/hobel/android/`):**
   - `git mv crates/hobel/android/src/main/java/dev/rune` -> `dev/hobel`.
   - Rename all `Rune*.kt` files and classes (`RuneActivity` -> `HobelActivity`, `RuneView` -> `HobelView`, `RuneClipboardProvider` -> `HobelClipboardProvider`, etc.), package `dev.hobel`, metadata `dev.hobel.lib_name`, channels/actions/authorities `dev.hobel.*` / `${applicationId}.hobel.*`, `build.gradle.kts`, `consumer-rules.pro`, `AndroidManifest.xml`.
   - Update all Rust JNI entrypoints (`Java_dev_rune_*` -> `Java_dev_hobel_*`) and JNI class lookups (`"dev/rune/..."` -> `"dev/hobel/..."`) across `crates/hobel/src/platform/android/`, `crates/hobel-media/src/session/android.rs`, `crates/hobel-notify/src/android.rs`, `crates/hobel/src/clipboard/android.rs`, `crates/hobel/src/credentials/android.rs`.
   - Update `scripts/android_app.py`, `scripts/android-manifest.xml`, `scripts/test_android_app.py`, and `examples/android-*/AndroidManifest.xml`, `examples/perf-lighthouse/AndroidManifest.xml`.
2. **iOS (`ios/HobelView/`):**
   - `git mv ios/RuneView` -> `ios/HobelView`, `Sources/CRuneView` -> `Sources/CHobelView`, `RuneView.h` -> `HobelView.h`, `Sources/RuneView` -> `Sources/HobelView`, `RuneHostView.swift` -> `HobelHostView.swift`, `RuneViewController.swift` -> `HobelViewController.swift`, `RuneViewHandle.swift` -> `HobelViewHandle.swift`, `Tests/RuneViewTests` -> `Tests/HobelViewTests`.
   - Rename C FFI symbols in `crates/hobel/src/platform/ios/ffi.rs`, `HobelView.h`, `examples/ios-hello/include/HobelView.h`, `scripts/ios-app`, `scripts/ios-lib`.

**Acceptance:** `python3 -m unittest scripts/test_android_app.py`, `cargo check --workspace --all-targets`, and `rg -n 'dev\.rune|dev/rune|RuneActivity|RuneHostView|CRuneView'` returns zero hits.

---

## Slice 3 — `Hobel.toml` Schema & `cargo metadata` Engine (`crates/hobel-cli`)

**Changes:**
1. Replace manual `Cargo.toml` walking/parsing in `crates/hobel-cli/src/config.rs` with a shared `cargo_meta.rs` module powered by `cargo metadata --format-version 1 --no-deps` (workspace root, target dir, packages, targets/bins/cdylibs/examples, features, version, manifest paths).
2. Implement `Hobel.toml` discovery (crate dir -> workspace root) and typed schema in `crates/hobel-cli/src/config.rs` (drop `rune.toml` and `[package.metadata.rune.*]`):
   - `[app]`: `name`, `id`, `version` (optional; defaults to Cargo package version), `build_number` (default `1`), `icon`, `schemes`
   - `[app.capabilities]`: `location`, `connectivity`, `biometrics`, `microphone`, `media_playback`, `background_jobs`, `share_targets`, `android_permissions`
   - `[assets]`: `paths`, `fonts`
   - `[run]`: `package`, `bin`, `features`, `mode` (`auto|hot|restart`), `port` (default `18745`), `web_port` (default `8080`), `patch`, `interactive`
   - `[build.desktop]`: `profile`, `features`
   - `[build.web]`: `out`, `opt`, `html`, `names`
   - `[build.android]`: `abis`, `min_sdk`, `manifest`, `kotlin_src`, `keystore`, `key_alias` (passwords remain env-only: `HOBEL_ANDROID_KS_PASS`, `HOBEL_ANDROID_KEY_PASS`)
   - `[build.ios]`: `deployment_target`, `sign`, `provisioning_profile`, `entitlements`
   - `[build.macos]`: `min_os`, `sign`
   - `[flavors.<name>]`: `id_suffix`, `name_suffix`, `features`, `define` (table of `KEY = "VAL"`, compiled via `HOBEL_DEFINE_<KEY>`)
3. Implement config resolution with clear precedence: built-in defaults < `Hobel.toml` < flavor overrides < CLI flags. Reject unknown keys with actionable errors so typos in `Hobel.toml` fail loudly.
4. Add focused unit tests in `crates/hobel-cli/src/config_tests.rs` covering parsing, defaults, flavor merging, unknown-key errors, and CLI override precedence.

**Acceptance:** `cargo test -p hobel-cli config` passes; every `Hobel.toml` section round-trips and validates cleanly.

---

## Slice 4 — Verb-First Flutter-Style CLI (`hobel` & `cargo-hobel`)

**Changes:**
1. **`crates/hobel-cli/Cargo.toml`:**
   - Two binaries: `[[bin]] name = "hobel" path = "src/main.rs"` and `[[bin]] name = "cargo-hobel" path = "src/bin/cargo_hobel.rs"` (calling the same entry point, stripping leading `"hobel"` arg when invoked as `cargo hobel ...`).
   - Add `[package.metadata.binstall]` for `cargo binstall hobel-cli`.
   - Set `DEFAULT_REPO_URL = "https://github.com/furbyhaxx/hobel"`.
2. **Verb-first command tree (keep each command in its own module under `crates/hobel-cli/src/`):**
   - `hobel create <path>` (`--name`, `--platforms desktop,android,web,ios`, `--path`, `--git`, `--rev`, `--app-id`, `--force`, `--no-git`, `--no-lockfile`): scaffolds `Cargo.toml`, `Hobel.toml`, `src/main.rs`, `src/view.rs`, platform entrypoints, and lockfile.
   - `hobel run` (`-d/--device desktop|web|android|ios|<serial>`, `--mode auto|hot|restart`, `--hot`, `--restart`, `--debug|--release|--perf|--profile <name>`, `--flavor <name>`, `--define KEY=VAL`, `--mobile[=phone|tablet]`, `--port`, `--open`, `-p`, `--bin`, `-F`, `--no-default-features`, `-j`, `--target-dir`, `-- <app-args>...`):
     - `desktop` (default): guarded hot reload or watch-and-restart loop.
     - `web`: watches + rebuilds wasm AND serves `out_dir` on a built-in pure-Rust HTTP server (`std::net::TcpListener`, proper MIME types + `Cross-Origin-*` headers, no `python3 -m http.server` needed), optional `--open`.
     - `android` / `<adb-serial>`: builds APK using `Hobel.toml`, installs, launches, and tails `Hobel` logs.
     - `ios` / `<sim-udid>`: builds and launches on iOS Simulator via embedded/wired `ios-app` driver on macOS (clear error on non-macOS).
   - `hobel build <desktop|web|apk|aab|macos|ios|ipa>` (`--release`, `--debug`, `--perf`, `--profile <name>`, `--flavor <name>`, `--build-name <ver>`, `--build-number <n>`, `--define KEY=VAL`, `--abi`, `--opt`, `--out`, `-p`, `--bin`, `--example`, `-F`, `--no-default-features`, `-j`, `--target-dir`):
     - Reads `[app]`, `[app.capabilities]`, `[build.<target>]`, and `[flavors.<name>]` from `Hobel.toml` and passes translated options into Cargo, `web.rs`, embedded `android_app.py`, embedded `mac_app_install.py` / `mac_app_bundle.py`, and `ios-app`.
   - `hobel install` (`-d <device|macos|ios>`, `--flavor`, `--bundle`, `--apk`, `--release`): installs an existing build artifact without rebuilding.
   - `hobel devices`: unified table listing `desktop` (host OS), `web` (built-in dev server), connected ADB Android devices, and (on macOS) booted/available iOS Simulators.
   - `hobel emulators` (`--launch <id>`): lists Android AVDs and iOS Simulators, launches one by id.
   - `hobel logs` (`-d <serial>`, `-- <adb-logcat-args>...`): streams device logs (default tag `Hobel`).
   - `hobel test` (`--headless`, `--no-strict`, `-- <cargo-test-args>...`): runs `cargo test` with `HOBEL_PAINT_KEEP_STRICT=1` (and `HOBEL_ALLOW_NO_GPU=1` when `--headless`).
   - `hobel check` (`--pins-only`, `--audit`, `--wasm-bindgen-cli`, `-- <cargo-args>...`): verifies Hobel git/patch pins + `Cargo.lock` + `cargo check` (and static audit when `--audit`).
   - `hobel audit` (`--strict`, `[path]`): static performance checks updated for `hobel` idioms.
   - `hobel doctor` (`--android`, `--web`, `--ios`): checks `rustc`, `cargo`, platform libs, `dx`, `wasm-bindgen-cli` / `wasm32-unknown-unknown`, Android SDK/NDK, iOS Xcode/simctl, and `Hobel.toml` + pins.
   - `hobel clean` (`--all`): runs `cargo clean` and removes Hobel web/android/ios/hot staging directories.
   - `hobel screenshot` (`-o <out.png>`, `--size WxH`, `--tree`, `--script <file>`, `-p`, `--bin`, `--example`, `-- <app-args>...`): runs the app headlessly to capture a PNG screenshot and/or dump the element tree.
   - `hobel completions <bash|zsh|fish|powershell>`: prints shell completion script for both `hobel` and `cargo-hobel`.
3. Add/update integration tests in `crates/hobel-cli/tests/` (`cli.rs`, `create_and_lockfile.rs`, `hot_dev.rs`, `web_server.rs`, `cargo_hobel.rs`).

**Acceptance:** `cargo test -p hobel-cli` passes; `hobel --help`, `cargo hobel --help`, `hobel devices`, `hobel completions bash`, and `hobel create` + `hobel check` smoke tests succeed.

---

## Slice 5 — Brand Assets, Final Logo, `site/`, `www/`, and `demo/`

*(Starts once user confirms heart-curl logo variant `H1`–`H4`.)*

**Changes:**
1. Create canonical brand assets in `assets/brand/` (or `site/src/brand/`):
   - `hobel-mark.svg` (Swiss red on dark rounded tile — chosen H-variant)
   - `hobel-mark-transparent.svg` (no tile background, for light/dark headers)
   - `hobel-mark-mono-dark.svg` & `hobel-mark-mono-light.svg`
   - `hobel-wordmark.svg` (icon + `hobel` typography)
2. Update `site/scripts/icons.ts` and regenerate all icons in `site/public/`:
   - `favicon.svg`, `favicon.ico` (16 & 32 px), `apple-touch-icon.png` (180 px), `icon-192.png`, `icon-512.png`, `og.png` (1200 × 630).
   - Visually inspect regenerated PNGs via `read` to verify crispness.
3. Update `site/src/brand/` (`Wordmark.tsx`, `pixels.ts` / `Logo.tsx`, `motion.ts`), `site/public/site.webmanifest`, `site/index.html`, `site/src/content.tsx`, `site/src/pages.tsx`, `site/src/routes.ts`, `site/package.json` from Rune to Hobel (`https://github.com/furbyhaxx/hobel`, Swiss red `#ff2a2a` ink).
4. Update `www/app/` (`hobel-www`) UI copy and branding.
5. Rename `demo/rune.mp4` -> `demo/hobel.mp4` and `demo/rune-poster.png` -> `demo/hobel-poster.png` (regenerate poster frame if it shows a "Rune" title card; check visually first).

**Acceptance:** Site icons visually verified, `site/` builds cleanly if bun/node toolchain is present, `hobel-www` builds cleanly, zero `Rune` brand copy left on site or `www`.

---

## Slice 6 — Scripts, CI Workflows, Docs, `AGENTS.md`, and Backlog

**Changes:**
1. Rename scripts: `scripts/check_rune_pins.py` -> `scripts/check_hobel_pins.py`, `scripts/check_rune_pins_tests.py` -> `scripts/check_hobel_pins_tests.py`, `scripts/rune-dev` -> `scripts/hobel-dev`, `scripts/rune-hot` -> `scripts/hobel-hot`, `scripts/test-rune-dev.py` -> `scripts/test-hobel-dev.py`.
2. Update all remaining scripts (`scripts/check-local.sh`, `scripts/publish-crates.sh`, `scripts/web-build.sh`, `scripts/mac_app_*.py`, `scripts/ios-*`, `scripts/bench-*.py`, `scripts/file-size.sh`, etc.) and `.github/workflows/*.yml`.
3. Update all docs and agent context files: `README.md`, `AGENTS.md`, all crate `AGENTS.md` and `README.md` files, `ARCHITECTURE.md`, `PLAN.md`, `ANDROID.md`, `IOS.md`, `WEB.md`, `examples/README.md`, `BACKLOG.md`, and `.project/backlog/B-0003-ios-media-and-notify.md` (keeping B-0003 ID intact, updating crate names to `hobel-media` / `hobel-notify`).
4. Add `changelog/unreleased/2026-12-10-hobel-rebrand-and-cli.md` documenting the rebrand, `Hobel.toml`, and verb-first CLI.

**Acceptance:** `bash scripts/file-size.sh`, `python3 scripts/check_artifacts.py .`, and Python script tests (`check_hobel_pins_tests.py`, `mac_app_install_tests.py`, `test_android_app.py`) all pass.

---

## Slice 7 — Full Verification Gate & Plan Closeout

**Changes:**
1. Run full workspace verification:
   - `bash scripts/check-local.sh --all --wasm --tests` (with `HOBEL_ALLOW_NO_GPU=1` if host is headless/GPU-less)
   - `cargo test -p hobel-cli`
   - Live smoke tests in `/tmp/opencode/hobel-smoke`:
     - `hobel create demo-app --path <repo-root> --platforms desktop,web,android --no-git`
     - `hobel check` and `cargo hobel check`
     - `hobel devices`, `hobel doctor`, `hobel audit`, `hobel build desktop`, `hobel completions zsh`
     - Clean up `/tmp/opencode/hobel-smoke` and `/tmp/opencode/hobel-logos` after proof.
2. Sweep the repo with `rg -i '\brune\b'` (excluding `vendor/`, `CHANGELOG.md`, `THIRD_PARTY_NOTICES.md`, `research/`) and fix any stray references.
3. Delete `.project/plans/0005-hobel-rebrand-and-cli/` in the closing commit with `Artifact-Deleted: PLAN-0005` and `Reason: completed Hobel rebrand, logo assets, and CLI overhaul`.

**Acceptance:** Every check above is green, working tree is clean with granular Conventional Commits on `dev`, and `PLAN-0005` is cleanly removed with trailers.
