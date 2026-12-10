# hobel-cli

Create, check, and run Hobel apps with `hobel`. The CLI works outside the Hobel checkout. Desktop commands need no Bash or Python; Android packaging uses Python 3.10+ and the standard Android toolchain.

## Install

```sh
cargo install --git https://github.com/anomalyco/hobel --rev <dev-rev> hobel-cli
```

Or from a local Hobel checkout:

```sh
cargo install --path crates/hobel-cli
```

## Commands

- `hobel new <name>` — scaffolds a working Hobel app with a pinned upstream `hobel` revision (resolving `dev` from upstream rather than pinning unpushed local or fork-only commits), matching `[patch.crates-io]` entries, `[features] hot = ["hobel/hot"]`, `[profile.hobel-hot]`, `hobel.toml`, a live-patchable `src/view.rs`, a headless spring test, and best-effort `Cargo.lock` generation (skip with `--no-lockfile`). Pass `--path <hobel-dir>` to target a local Hobel checkout, or `--rev <sha>` / `--git <url>` to customize the pin.
- `hobel dev` — runs your app in development mode:
  - On macOS and Linux with Dioxus CLI `0.7.10` (`dx`) installed and `[features] hot` present, runs guarded live function-body hot patching (with the AST contract guard embedded directly in `hobel`, so no external guard binary or Python/Bash script is needed) and automatically rebuilds and relaunches on structural/state edits. `dx`'s interactive TUI (build progress list and keyboard shortcuts) is enabled automatically when attached to a TTY and can be overridden with `--interactive[=<bool>]`, `--no-interactive`, or `[dev] interactive`.
  - When `dx` `0.7.10` is not installed — or by default on Windows, where stock upstream `dx` `0.7.10` has known patching bugs — automatically falls back to a native watch-and-restart `cargo run` loop. Pass `--mode hot` to require `dx` hot patching or `--mode restart` to always use watch-and-restart. Set `HOBEL_DX=/path/to/dx` (or `HOBEL_DX_UNPINNED=1`) to use a patched or newer Dioxus CLI build without hitting the exact `0.7.10` version pin. Hot-patch builds default `CARGO_TARGET_DIR` to the workspace's own `target/` directory (overridable via `--target-dir` or `HOBEL_DEV_TARGET_DIR`).
- `hobel check` — verifies Hobel git URL, revision, `[patch.crates-io]` list, and `Cargo.lock` alignment (plus optional `--wasm-bindgen-cli`), then runs `cargo check` (or `--pins-only`).
- `hobel doctor` — inspects `rustc`, `cargo`, platform prerequisites (Windows GNU `dlltool`, Linux `libxkbcommon`/`libwayland-client`), `dx` `0.7.10` status, and the current project's config and pins.
- `hobel android run` — builds, installs, and launches an Android app. Start with `hobel new my-app --android` (or `--mobile` for Desktop + Android + Web) and `hobel doctor --android` to check your tools. See the [Android guide](../../ANDROID.md) for signing, multi-ABI builds, and App Bundles.
- `hobel dev --mobile [phone|tablet]` — previews any Hobel app on desktop at phone (`390×844`, safe area `[47, 0, 34, 0]`, touch controls) or tablet (`820×1180`, safe area `[24, 0, 20, 0]`, touch controls) metrics. Press `F8` to toggle a simulated `300 pt` soft keyboard inset.
- `hobel web build` / `hobel web dev` — builds or watch-rebuilds a Hobel app for `wasm32-unknown-unknown` with `wasm-bindgen`, atomic staging, `index.html`, and `reload.js` in pure Rust (no Bash or Python required).
- `hobel audit [--strict] [path]` — runs static performance checks over a Hobel app's Rust sources (blocking calls near `view`/`poll`/`init`, `.virtualize` over built rows, unconditional short `wake_after`, whole-rect `.layout()` reads, missing `live_only`, unbounded static maps).

## Project configuration

Defaults can be placed in `hobel.toml`:

```toml
[dev]
patch = ["src/view.rs", "src/ui/**/*.rs"]
features = []
bin = "my-app"
```

Or in `Cargo.toml` under `[package.metadata.hobel.dev]`. Precedence is: built-in defaults < `Cargo.toml` metadata < `hobel.toml` < CLI flags.
