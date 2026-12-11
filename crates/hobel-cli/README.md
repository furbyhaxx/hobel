# hobel-cli (`hobel` & `cargo hobel`)

Verb-first CLI and Cargo plugin for creating, running, building, testing, and checking Hobel applications across desktop, web, Android, macOS, and iOS, driven by a single `Hobel.toml` configuration file.

## Install

```sh
cargo install --git https://github.com/furbyhaxx/hobel --rev <dev-rev> hobel-cli
```

Or from a local Hobel checkout:

```sh
cargo install --path crates/hobel-cli
```

Installing `hobel-cli` puts both `hobel` and `cargo-hobel` on `PATH`, so `hobel run` and `cargo hobel run` behave identically. Binary releases also include `[package.metadata.binstall]` metadata for `cargo binstall hobel-cli`.

## Commands

| Command | Purpose |
|---|---|
| `hobel create <path>` | Scaffold a Hobel app (`Cargo.toml`, `Hobel.toml`, `src/view.rs`, headless spring test, lockfile). Select targets with `--platforms desktop,android,web,ios`. |
| `hobel run [-d <device>]` | Run on `desktop` (default, guarded live fn-body hot patching via `dx` 0.7.10 or watch-and-restart fallback), `web` (built-in localhost HTTP server + live reload), `android` / `<adb-serial>`, or `ios`. |
| `hobel build <target>` | Build `desktop`, `web`, `apk`, `aab`, `macos`, `ios`, or `ipa` using `Hobel.toml` metadata, capabilities, and optional `--flavor <name>`. |
| `hobel install [-d <device>]` | Install a built APK, iOS Simulator `.app`, or macOS `~/Applications` bundle without rebuilding. |
| `hobel devices` | List all available targets (`desktop`, `web`, connected Android ADB devices, and booted iOS Simulators). |
| `hobel emulators [--launch <id>]` | List or launch Android AVDs and iOS Simulators. |
| `hobel logs [-d <serial>]` | Stream device logs (defaults to the `Hobel` logcat tag). |
| `hobel test [--headless]` | Run `cargo test` with `HOBEL_PAINT_KEEP_STRICT=1` (and `HOBEL_ALLOW_NO_GPU=1` under `--headless`). |
| `hobel check [--pins-only] [--audit]` | Validate `Hobel.toml`, Hobel git URL/rev/`[patch.crates-io]`/`Cargo.lock` alignment, and `cargo check`. |
| `hobel audit [--strict] [path]` | Static performance checks over Rust sources (blocking calls near `view`/`poll`, whole-rect layout reads, missing `live_only`, unbounded static maps). |
| `hobel doctor [--android] [--web] [--ios]` | Diagnose `rustc`, `cargo`, platform libraries, `dx` 0.7.10, `wasm32`/`wasm-bindgen`, Android SDK/NDK, Xcode, and project pins. |
| `hobel clean` | Run `cargo clean` and remove `target/{web,android,ios}` plus the hot-reload staging mirror. |
| `hobel screenshot [-o out.png] [--tree]` | Run the app headlessly to render a PNG screenshot (`--scene`, `--size`, `--script`) or dump the element tree. |
| `hobel inspect [--socket <path>] [--snapshot \| --pick <x,y> \| --frames]` | Query a compatible Unix inspector socket and print JSON. The live Hobel server is not yet integrated. |
| `hobel completions <shell>` | Print shell completions for `bash`, `zsh`, `fish`, or `powershell`. |

## Inspect a local socket

```sh
hobel inspect --pick 100,50
```

The Unix client speaks version 1 newline-delimited JSON to a compatible inspector server. Hobel's live server is not yet integrated. Omit `--socket` to discover a single socket in `XDG_RUNTIME_DIR`, or in `/tmp` when it is unset. If several exist, choose one with `--socket`.

`--snapshot` is the default. `--frames` returns up to 240 retained frames, stopping when the server returns an `Error` with message `frame index out of range`. The client waits up to five seconds for each response and rejects responses over 16 MiB. Other platforms are not yet supported.

## `Hobel.toml`

`Hobel.toml` (capital `H`, placed beside `Cargo.toml` or at the workspace root) is the single project configuration file. Precedence: built-in defaults < `Hobel.toml` < `--flavor <name>` < CLI flags.

```toml
[app]
name = "My App"
id = "ch.example.my_app"
version = "0.1.0"        # Optional; defaults to Cargo.toml [package].version
build_number = 1
icon = "assets/icon.png"
schemes = ["myapp"]

[app.capabilities]
location = false
connectivity = false
biometrics = false
microphone = false
media_playback = false
background_jobs = false
share_targets = []
android_permissions = []

[assets]
paths = ["assets/"]
fonts = []

[run]
bin = "my-app"
features = []
mode = "auto"            # auto | hot | restart
port = 18745
web_port = 8080
patch = ["src/view.rs", "src/ui/**/*.rs", "src/main.rs"]
interactive = true

[build.desktop]
profile = "release"
features = []

[build.web]
out = "target/web"
opt = true
html = true
names = false

[build.android]
abis = ["arm64-v8a"]
min_sdk = 26

[build.ios]
deployment_target = "15.0"

[build.macos]
min_os = "13.0"

[flavors.staging]
id_suffix = ".staging"
name_suffix = " (Staging)"
features = ["staging"]
define = { API_URL = "https://staging.example.com" }
```

Values in `define` (and `--define KEY=VALUE` on `hobel run` / `hobel build`) are exported to Cargo builds as `HOBEL_DEFINE_<KEY>`, readable at compile time with `option_env!("HOBEL_DEFINE_API_URL")`.
