# Hobel Setup, `Hobel.toml`, Pins, and CLI

Read this reference when scaffolding a new Hobel project, aligning `[patch.crates-io]` pins, editing `Hobel.toml`, or running `hobel` / `cargo hobel` CLI commands.

## Install and scaffold

Install `hobel` and `cargo-hobel` (both binaries come from `hobel-cli`):

```sh
# Latest dev branch from GitHub:
cargo install --git https://github.com/furbyhaxx/hobel --branch dev hobel-cli

# Or pinned to an exact dev commit (reproducible):
cargo install --git https://github.com/furbyhaxx/hobel --rev <dev-rev> hobel-cli

# Or from a local Hobel checkout:
cargo install --path crates/hobel-cli

# Or prebuilt release binary via cargo-binstall:
cargo binstall hobel-cli
```

Scaffold an app and optionally copy Hobel's Agent Skills into the new repo (or `~/.agents/skills`):

```sh
hobel create my-app --platforms desktop,android,web --with-skill
cd my-app
hobel doctor
hobel run

# Install or refresh skills separately (copies self-contained files — safe on shared/network mounts):
hobel skill list
hobel skill install --claude-symlink             # into ./.agents/skills (+ .claude/skills symlink)
hobel skill install --global                     # into ~/.agents/skills
hobel skill install --only hobel,hobel-mobile    # subset only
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
# tokens = "tokens.json" # debug desktop, Android or iOS Simulator
# reload_assets = ["icons/mark.svg"]
# literals = ["src/lib.rs"]
port = 18745
web_port = 8080
patch = ["src/ui/**/*.rs", "src/theme.rs"]
interactive = true

[build.desktop]
profile = "release"
features = []

[build.web]
out = "target/web"
opt = true               # wasm-opt -Oz on release builds; needs Binaryen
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
| `hobel create <path>` | Scaffold an app (`--platforms desktop,android,web,ios`, `--name`, `--app-id`, `--rev`, `--path`, `--with-skill`). |
| `hobel run [-d <device>]` | Run on `desktop` (guarded live fn-body hot patching or restart), `--mobile phone\|tablet`, `-d web --open`, `-d android`, or `-d ios`. |
| `hobel build <target>` | Build `desktop`, `web`, `apk`, `aab`, `macos`, `ios`, or `ipa` (`--release`, `--flavor`, `--abi`, `--build-name`, `--build-number`, `--out`). |
| `hobel install [-d <device>]` | Install a built APK, iOS Simulator `.app`, or macOS bundle without rebuilding. |
| `hobel devices` | List available targets (`desktop`, `web`, ADB devices, booted iOS Simulators). |
| `hobel emulators [--launch <id>]` | List or launch Android AVDs and iOS Simulators. |
| `hobel logs [-d <serial>]` | Stream device logs (defaults to the `Hobel` logcat tag). |
| `hobel test [--headless]` | Run `cargo test` with `HOBEL_PAINT_KEEP_STRICT=1` (`--headless` adds `HOBEL_ALLOW_NO_GPU=1`). |
| `hobel check [--pins-only] [--audit]` | Validate `Hobel.toml`, `[patch.crates-io]` + `Cargo.lock` pins, and `cargo check`. |
| `hobel audit [--strict] [path]` | Static performance audit over Rust sources. |
| `hobel doctor [--android] [--web] [--ios]` | Diagnose Rust, platform libs, `dx`, `wasm32`/`wasm-bindgen`/`wasm-opt`, Android SDK/NDK, Xcode, and pins. |
| `hobel clean` | Run `cargo clean` and remove `target/{web,android,ios}` plus hot-reload mirror. |
| `hobel screenshot [-o out.png] [--tree]` | Headless PNG and element tree; add `--device` or `--socket` to capture the running app instead. |
| `hobel inspect [options]` | Use `--ui` with connection options to open the native inspector. Omit it to query, capture, or drive a running debug app. Use `--device` for mobile or `--socket` for a local endpoint. |
| `hobel preview [dir\|file]` | Zero-recompile GPU UI preview from TSX/JSX/TS/JS with cached WASM + SSE live reload, all built-in + custom widgets (`--widgets`, `--player`), and `answers.jsonl` submission (`--answers`). |
| `hobel skill <list\|install>` | List or install embedded Hobel Agent Skills (`--dir`, `--global`, `--only`, `--claude-symlink`). |
| `hobel completions <shell>` | Generate shell completions (`bash`, `zsh`, `fish`, `powershell`). |
| `hobel help [cmd]` / `hobel version` | Print command help or CLI version. |

### Attach the live inspector

Desktop: launch with `HOBEL_INSPECT=1`, then run `hobel inspect --snapshot`. On Unix, the CLI discovers a single desktop socket; use `--socket <path>` to choose one explicitly. On Windows, the app prints its port and token. For an existing TCP listener, pass `--socket <port>` (or `--socket 127.0.0.1:<port>`) and set `HOBEL_INSPECT_TOKEN` to the app's token.

Android: install a debug APK, choose a fresh token, and cold-launch the inspector alias over adb:

```sh
export HOBEL_INSPECT_TOKEN="$(openssl rand -hex 24)"
adb -s "$serial" shell am force-stop "$app_id"
adb -s "$serial" shell am start -n "$app_id/dev.hobel.HobelInspect" \
  --ei hobel.inspect.port 19847 --es hobel.inspect.token "$HOBEL_INSPECT_TOKEN"
hobel inspect -d "$serial" --snapshot
```

iOS Simulator: launch the debug app with `SIMCTL_CHILD_HOBEL_INSPECT_PORT=19847` and `SIMCTL_CHILD_HOBEL_INSPECT_TOKEN="$HOBEL_INSPECT_TOKEN"` in the environment of `xcrun simctl launch`; attach using `hobel inspect -d ios-simulator --snapshot` or the simulator's ID. On a USB-connected iPhone or iPad, set `HOBEL_INSPECT_PORT` and `HOBEL_INSPECT_TOKEN` in the Xcode Run scheme, then use `hobel inspect -d ios:<udid> --snapshot` with `iproxy` or `pymobiledevice3` installed on the host.

`--port` overrides the remote port (default `19847`); it must match the app launch. `--token` can override the environment token, but using the environment keeps it out of the inspector CLI's process arguments. The app listens only on loopback. On ordinary command exit or a query error, the CLI tears down its forward.

A snapshot includes the presented element tree, accessibility, and insets in logical points (`safeArea` is top, right, bottom, left; `keyboardInset` is the keyboard's bottom overlap). Use `--record` while interacting with the app to capture frames; recording alone does not make an idle app redraw.

For a live before/after check, use a stable key from the tree:

```sh
hobel inspect --query 'role:button:Save'
hobel inspect --tap key:save --settle --screenshot saved.png
hobel inspect --tap key:menu --burst open.png --frames 12 --duration-ms 500
```

- Use `--gestures` to diagnose nested gesture conflicts. It starts before actions and captures the last 512 arena events even without a redraw. Check `dropped` for overflow. Group by source and pointer, then match each candidate `id` to `Accepted`, `LastStanding`, `Lost`, or a cancellation. `path` is null for removed nodes or paths over 1024 bytes. Combine with `--record` for `gestures.events` and `query` frame timings on the same millisecond clock. Mouse presses without competing ancestor drags bypass the arena.
- `--screenshot` (`--snap`) writes a PNG. `--burst` starts before the first action and holds for `--duration-ms` after the actions (default 1000 ms); it captures rendered frames, not duplicate samples from an idle app. A `.png` path writes a contact sheet (`--cols`, `--gap`); a directory gets numbered PNGs and `manifest.json` with per-frame timings. `--crop x,y,w,h` is in logical points.
- Use `--tap`, `--double-tap`, `--tap-text`, `--tap-role`, `--scroll`, `--swipe`, `--type`, `--key`, or `--action … --target …` in argument order. A target is `x,y`, `key:<key>`, `text:<text>`, `role:<role>[:<name>]`, or a bare key. A swipe defaults to 10 steps over 250 ms; use `--steps` and `--duration-ms` to override.
- Use `--settle` / `--settle-ms` to poll for idle rather than guessing a screenshot delay. The default timeout is 5000 ms. A timed burst uses its recording duration instead. A timeout reports whether the app was animating, needed a frame, and why.
- Use `--script flow.json` to run steps like `[{"type":"tap","target":"key:save"},{"type":"settle"},{"type":"screenshot","out":"saved.png"}]` on one connection. Also supports `double_tap`, `swipe`, `scroll`, `type`, `key`, `action`, `wait`, `snapshot`, `burst` (with an optional nested action), `highlight`, `hover`, and `motion_scale`. Script paths are relative to the CLI's working directory.

### Live TSX/JSX UI preview (`hobel preview`)

Use `hobel preview` for interactive design rounds, questionnaires, and live UI prototyping without Rust rebuilds per edit:

```sh
hobel preview examples/preview-wizard --theme fluent --viewport split --answers answers.jsonl
hobel preview ./round1 --widgets ./custom-widgets.tsx --host 0.0.0.0 --port 4173
hobel preview ./round1 --player my-preview-player --player-manifest Cargo.toml
hobel preview --catalog
```

- Built-in themes: `kit`, `opencode`, `fluent`, `islands`, `islands-navy`, `islands-slate` (plus any custom theme registered by `--player`).
- Stateful widgets (`textInput`, `textArea`, `searchBox`, `select`, `accordion`, `slider`, `rating`) require an explicit `key` prop and store their `TextEdit`/UI state in Rust outside the JS VM so SSE hot reloads keep user input intact.
- Custom widgets work in two modes: zero-compile TSX modules (`--widgets ./widgets.tsx` or local `widgets.tsx`, imported via `@hobel/widgets`) and custom Rust widgets via `hobel_preview::PreviewApp::with_widget(...)` + `--player <crate>`.
- `@hobel/preview` exports `submit(payload)` (appends JSONL to `--answers`), `draft(payload)`, `fieldValue(key)`, `setFieldValue(key, value)`, `notify(msg)`, `theme()`, `viewport()`, and `dark()`.

### Headless preview

For native PNGs, run `hobel preview ./round1 --snapshot pictures --entry init.tsx --size 390x844@3 --size 1440x900 --state empty --dark --tree --json`. It prints one object with `pictures` and `findings`, without a server or browser. `snapshot` is a default `hobel-cli` feature; enable it explicitly when rebuilding a lean CLI.

Check `contrast` findings even without `--tree`. Each message names the effective text and background colours or the unknown colour. `--tree` also shows the worst `contrast` pair and ratio on passing labels. See the `hobel-preview` skill for how to correct a finding.

Run `hobel preview ./round1 --bundles-only --port 0 --json` for an embedded player.
In server mode `--json` implies `--bundles-only`: no browser, WASM build or Cargo child. Read the bound
port from `{"event":"listening","port":N}` and the failed-file count from each
`{"event":"bundle","rev":N,"errors":N}` line, including revision 1. Stop with Ctrl+C
or SIGTERM. Only `GET /api/bundle` and `GET /api/events` (SSE `connected` with `rev`,
then `reload` with the complete bundle) are served.

`hobel preview ./round1 --emit-bundle preview.bundle --no-watch` writes the same JSON
once, without a server. Both modes set `error` to null **even if `errors` has entries**:
use `errors[path]` to show a failed screen's `line`, `column` and `message` without
discarding healthy `bytecode`. Paths use `/`; positions are one-based or null for file-wide
errors. The browser player also receives the first diagnostic in `error`, null on success.
The `files` map includes `.toml`, `.json` and `.md` text. Check compatibility with
`hobel --version --json` (`version`, full Git `rev` or null when unavailable, numeric `format`).

## Debug reload for Rust apps

Desktop hot mode uses native filesystem notifications with periodic reconciliation and a polling fallback. Rust function-body patches still use the AST guard and compiler. Structural edits restart the app.

To refresh a theme without recompiling, set `[run]` key `tokens = "tokens.json"` or `tokens = "theme.toml"` in `Hobel.toml`. Create a flat JSON object or TOML table of string values in that relative file (65,536 bytes maximum). Register `AppHandle::watch_dev_tokens` from `App::on_ready` and return true from its callback when visible state changes. The desktop default debug profile receives the initial snapshot and later valid edits over authenticated loopback. Invalid edits leave the last valid snapshot in place. For an existing `App`, capture `let handle = app.handle();` before `app.on_ready(move |_| handle.watch_dev_tokens(apply)).run();`. Use a function `apply(&mut State, &std::collections::BTreeMap<String, String>) -> bool` that validates all values before mutating app state.

For binary assets add `reload_assets = ["icons/mark.svg"]` under `[run]` (32 files, 768 KiB total). Use `AppHandle::watch_dev_reload` instead of `watch_dev_tokens`, store a clone of the `&hobel::DevReload` snapshot in app state, access `.tokens()` or `.asset("icons/mark.svg")` and optionally append `.children(state.dev.overlay())` to the root for reload status and errors. Decode on a worker with bounded decoded pixels.

For compiler-free Rust literals, set `literals = ["src/lib.rs"]` under `[run]`. Store the full `watch_dev_reload` snapshot and use `hobel::dev_literal!(s.dev, "gap", 12.0f32)` in an ordinary expression. Use unique stable string IDs and string or explicitly typed numeric defaults. On desktop, registered literal sessions run `cargo check` before handing Rust-only fallback edits to the compiler. A failed check keeps the running state and reports the first error in `DevReload::overlay`. See `examples/mobile-lab`.

## Linux build prerequisites

Desktop Linux links `libxkbcommon` and `libwayland-client` (`libxkbcommon-dev libwayland-dev` on Debian/Ubuntu, plus `libxkbcommon-x11-0` and `mesa-vulkan-drivers` for X11/Vulkan). Wayland-only apps can turn off default `x11` via `default-features = false` on `hobel`.

For Android and iOS Simulator, use the same callback and debug inputs. A registered source edit during packaging invalidates the session. Restart for structural edits or after losing the connection. The mobile source budget is 4 MiB. Supported numeric suffixes are `i32`, `u32`, `usize`, `f32` and `f64`. Use the fully qualified macro outside other macros.

### Packaging Cargo dependencies

`hobel build` collects `[package.metadata.hobel.assets]` from reachable
packages. Map globally unique IDs to files inside each declaring crate.
Desktop profile and web output directories contain
`hob-assets/<package>/manifest.json` with version 1 and a `blake3` map
from IDs to sibling content filenames. See `crates/hobel-cli/README.md`
for the full schema and native bridge options.
