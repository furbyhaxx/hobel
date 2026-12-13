# Hobel Setup, `Hobel.toml`, Pins, and CLI

Read this reference when scaffolding a new Hobel project, aligning `[patch.crates-io]` pins, editing `Hobel.toml`, or running `hobel` / `cargo hobel` CLI commands.

## Install and scaffold

```sh
cargo install --git https://github.com/furbyhaxx/hobel --rev <dev-rev> hobel-cli
hobel create my-app --platforms desktop,android,web
cd my-app
hobel doctor
hobel run
```

Every subcommand works identically as `hobel <cmd>` or `cargo hobel <cmd>`.

## Required `[patch.crates-io]` alignment

Pin Hobel to a `dev` commit (`dev` is fast-forward-only and never rewritten). Because Cargo does not inherit `[patch.crates-io]` from git dependencies, every workspace root `Cargo.toml` must declare all 10 patches at the **exact same git URL and `rev`** as its `hobel` dependency:

```toml
[dependencies]
hobel = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev-rev>" }
hobel-kit = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev-rev>" }

[patch.crates-io]
wgpu-hal = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev-rev>" }
naga = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev-rev>" }
winit = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev-rev>" }
sctk-adwaita = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev-rev>" }
parley_engine = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev-rev>" }
accesskit_windows = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev-rev>" }
accesskit_atspi_common = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev-rev>" }
accesskit_unix = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev-rev>" }
accesskit_macos = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev-rev>" }
accesskit_android = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev-rev>" }
```

Always verify pin alignment with `hobel check --pins-only` (or `python3 scripts/check_hobel_pins.py` inside a Hobel checkout) and confirm zero Cargo `Patch ... was not used` warnings.

- Patch `winit` and `sctk-adwaita` together (Wayland corner radius contract).
- Patch `accesskit_atspi_common` and `accesskit_unix` together on Linux (AT-SPI `TableCell` contract).
- For offline or mirrored runners, prefer `git config --global url."<mirror>".insteadOf "https://github.com/furbyhaxx/hobel"` with `[net] git-fetch-with-cli = true` so `Cargo.lock` stays identical.

## `Hobel.toml` schema

Place `Hobel.toml` (capital `H`) beside `Cargo.toml` or at the workspace root. Precedence: defaults < `Hobel.toml` < `--flavor <name>` < CLI flags. Unknown keys are rejected.

```toml
[app]
name = "My App"
id = "ch.example.my_app"
version = "0.1.0"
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
alarms = false
exact_alarms = false
alarm_clock = false
full_screen_alarms = false
share_targets = []
android_permissions = []

[assets]
paths = ["assets/"]
fonts = []

[run]
package = "my-app"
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
features = []

[build.android]
abis = ["arm64-v8a"]     # arm64-v8a, x86_64 (armeabi-v7a unsupported)
min_sdk = 26
manifest = "AndroidManifest.xml"
kotlin_src = ["android/src"]
keystore = ""
key_alias = ""
features = []

[[build.android.shortcuts]]
id = "new"
label = "@string/new_item"
icon = "@drawable/ic_new"
url = "myapp://home/new"

[[build.android.widgets]]
id = "recent"
label = "@string/recent_items"
empty = "@string/open_app"
url = "myapp://home/list"

[build.ios]
deployment_target = "15.0"
sign = ""
provisioning_profile = ""
entitlements = ""
features = []

[build.macos]
min_os = "13.0"
sign = ""
features = []

[flavors.staging]
id_suffix = ".staging"
name_suffix = " (Staging)"
features = ["staging"]
define = { API_URL = "https://staging.example.com" }
```

`define` entries (and `--define KEY=VALUE`) are exposed as `HOBEL_DEFINE_<KEY>` at compile time (`option_env!("HOBEL_DEFINE_API_URL")`).

## CLI command reference

| Command | Purpose |
| --- | --- |
| `hobel create <path>` | Scaffold an app (`--platforms desktop,android,web,ios`, `--name`, `--app-id`, `--rev`, `--path`). |
| `hobel run [-d <device>]` | Run on `desktop` (guarded live fn-body hot patching or restart), `--mobile phone\|tablet`, `-d web --open`, `-d android`, or `-d ios`. |
| `hobel build <target>` | Build `desktop`, `web`, `apk`, `aab`, `macos`, `ios`, or `ipa` (`--release`, `--flavor`, `--abi`, `--build-name`, `--build-number`, `--out`). |
| `hobel install [-d <device>]` | Install a built APK, iOS Simulator `.app`, or macOS bundle without rebuilding. |
| `hobel devices` | List available targets (`desktop`, `web`, ADB devices, booted iOS Simulators). |
| `hobel emulators [--launch <id>]` | List or launch Android AVDs and iOS Simulators. |
| `hobel logs [-d <serial>]` | Stream device logs (defaults to the `Hobel` logcat tag). |
| `hobel test [--headless]` | Run `cargo test` with `HOBEL_PAINT_KEEP_STRICT=1` (`--headless` adds `HOBEL_ALLOW_NO_GPU=1`). |
| `hobel check [--pins-only] [--audit]` | Validate `Hobel.toml`, `[patch.crates-io]` + `Cargo.lock` pins, and `cargo check`. |
| `hobel audit [--strict] [path]` | Static performance audit over Rust sources. |
| `hobel doctor [--android] [--web] [--ios]` | Diagnose Rust, platform libs, `dx`, `wasm32`/`wasm-bindgen`, Android SDK/NDK, Xcode, and pins. |
| `hobel clean` | Run `cargo clean` and remove `target/{web,android,ios}` plus hot-reload mirror. |
| `hobel screenshot [-o out.png] [--tree]` | Headless PNG render (`--scene`, `--size`, `--script`) and element tree dump. |
| `hobel inspect [--snapshot \| --pick <x,y> \| --frames \| --record <n>]` | Query a running local desktop app started with `HOBEL_INSPECT=1`. |
| `hobel completions <shell>` | Generate shell completions (`bash`, `zsh`, `fish`, `powershell`). |
| `hobel help [cmd]` / `hobel version` | Print command help or CLI version. |

## Linux build prerequisites

Desktop Linux links `libxkbcommon` and `libwayland-client` (`libxkbcommon-dev libwayland-dev` on Debian/Ubuntu, plus `libxkbcommon-x11-0` and `mesa-vulkan-drivers` for X11/Vulkan). Wayland-only apps can turn off default `x11` via `default-features = false` on `hobel`.
