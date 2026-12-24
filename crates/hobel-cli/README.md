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
| `hobel create <path>` | Write a small finished app to build on: adaptive navigation, list and detail, forms, saving, dark mode, icon, review scenes and tests. It covers desktop, Android, web and iOS; `--platforms desktop,web` narrows it. |
| `hobel run [-d <device>]` | Run on `desktop` (default, guarded live fn-body hot patching via `dx` 0.7.10 or watch-and-restart fallback), `web` (built-in localhost HTTP server + live reload), `android` / `<adb-serial>`, or `ios`. |
| `hobel build <target>` | Build `desktop`, `web`, `apk`, `aab`, `macos`, `ios`, or `ipa` using `Hobel.toml` metadata, capabilities, and optional `--flavor <name>`. |
| `hobel install [-d <device>]` | Install the newest built APK, the iOS Simulator `.app`, or the macOS `~/Applications` bundle without rebuilding. |
| `hobel devices` | List all available targets (`desktop`, `web`, connected Android ADB devices, and booted iOS Simulators). |
| `hobel emulators [--launch <id>]` | List or launch Android AVDs and iOS Simulators. |
| `hobel logs [-d <serial>]` | Stream device logs (defaults to the `Hobel` logcat tag). |
| `hobel test [--headless]` | Run `cargo test` with `HOBEL_PAINT_KEEP_STRICT=1` (and `HOBEL_ALLOW_NO_GPU=1` under `--headless`). |
| `hobel check [--pins-only] [--audit]` | Validate `Hobel.toml`, Hobel git URL/rev/`[patch.crates-io]`/`Cargo.lock` alignment, and `cargo check`. |
| `hobel audit [--strict] [path]` | Static performance checks over Rust sources (blocking calls near `view`/`poll`, whole-rect layout reads, missing `live_only`, unbounded static maps). |
| `hobel doctor [--android] [--web] [--ios]` | Diagnose `rustc`, `cargo`, platform libraries, `dx` 0.7.10, `wasm32`/`wasm-bindgen`/`wasm-opt`, Android SDK/NDK, Xcode, and project pins. |
| `hobel clean` | Run `cargo clean` and remove `target/{web,android,ios}` plus the hot-reload staging mirror. |
| `hobel screenshot [-o out.png] [--tree]` | Render headlessly. Add `--device` or `--socket` to capture a running debug app instead. |
| `hobel review [--strict] [--json]` | Render contact sheets across devices and themes and check layout, typography, contrast and accessibility. |
| `hobel inspect [--socket <path\|port> \| --device <id>] [options]` | Query, capture, or drive a running debug app. |
| `hobel preview [dir\|file]` | Zero-recompile GPU UI preview from TSX/JSX/TS/JS scripts with browser WASM + SSE hot reload, stateful widgets, and `answers.jsonl` submission. |
| `hobel skill <list\|install>` | List or install Hobel's embedded Agent Skills (`--dir`, `--global`, `--only`, `--claude-symlink`). |
| `hobel completions <shell>` | Print shell completions for `bash`, `zsh`, `fish`, or `powershell`. |

## Review the UI

```sh
hobel review
hobel review --scenes default --devices phone,desktop --themes dark -o review
```

Run from the app project. The CLI builds one debug executable and captures the default state and every named `AppSpec::scenes` entry on phone, tablet and 1280×800 desktop, in light and dark mode. Use `--scenes`, `--devices` and `--themes` to narrow the matrix.

Open every `sheet-<scene>.png` in Cargo's `target/hobel-review` directory. Each row shows the selected devices at equal height, light above dark. The checks can flag mechanical problems but cannot judge the design. `report.md` and `report.json` group findings and fixes. Each capture also has a full-size PNG and a JSON tree. Use a dedicated directory for `-o`: the next run replaces previous review files there.

Errors exit 1; `--strict` also fails for warnings. `--json` prints the report to stdout. Select a target with `--manifest-path`, `-p`, `--bin` or `--example`; pass `--features`, `--no-default-features` or `--flavor` to configure the build. `--exe <path>` skips compilation and needs a debug or tooling-enabled executable. Run it in the matching package so the color scan checks the right `src` tree.

## Which revision does create use?

`hobel create` prints the revision it pins. It prefers the CLI's own commit on a published branch, choosing the official GitHub repository when it has that commit. Otherwise it uses the closest published Hobel ancestor and warns when bundled skills may describe newer APIs. Without local evidence of a published commit it queries `dev`, or tracks the branch if offline.

Use `--git <url> --rev <sha>` to pin another source or `--path <checkout>` for local development. Distributors can set `HOBEL_REPO_URL` and `HOBEL_CLI_REV` when building the CLI to override the detected defaults.

## Desktop hot reload

In hot mode, `hobel run` watches source directories for native filesystem events. A short batching window groups repeated saves. The CLI rereads changed files and checks Rust edits against the existing AST guard before updating the compiler mirror. Structural edits and changes outside patch globs still restart the app. Rust edits still require compilation.

The CLI reconciles the source tree once per second to catch missed notifications. If the host cannot start a watcher, it falls back to polling. The separate restart mode and TSX preview server keep their own file watchers.

### Change tokens without restarting

For a desktop debug run, add this to `Hobel.toml` and create `tokens.json` beside it.

```toml
[run]
mode = "restart"
tokens = "tokens.json"
```

Use a flat JSON object such as `{"accent":"#207060","title":"Inbox"}`. Register `AppHandle::watch_dev_tokens` from `App::on_ready`. Its callback takes `&mut S` and `&std::collections::BTreeMap<String, String>`. Return `true` only when the visible state changed.

Start `hobel run`. The CLI sends the initial snapshot and later edits over a loopback connection authenticated with a fresh secret for each launch. The file path must be relative to the config directory. Use a regular `.json` file up to 65,536 bytes. Invalid edits keep the previous values. Only this file bypasses the rebuild watcher. The default desktop debug profile supports both restart and `dx` hot mode. You can also choose a flat TOML theme such as `tokens.toml` with `accent = "#207060"`. Release builds and custom profiles skip the channel.

### Reload binary assets and show inline diagnostics

Set `reload_assets = ["icons/mark.svg"]` under `[run]` to send full, content-checked snapshots. Give paths relative to `Hobel.toml`, with forward slashes. The limit is 32 regular asset files and 768 KiB of encoded data in total. Keep image decoding on a worker and limit decoded pixel memory separately.

Register `handle.watch_dev_reload(apply)` once, in place of `watch_dev_tokens`. In `fn apply(state: &mut State, next: &hobel::DevReload) -> bool`, clone `next` into app state and return true for a visible update. Read `next.asset("icons/mark.svg")` and `next.tokens()`. Append `.children(state.dev.overlay())` to the root for an optional status badge. Invalid files preserve the last complete snapshot and report a diagnostic.

### Patch registered literals

For a desktop debug run set `literals = ["src/lib.rs"]` under `[run]`, register `watch_dev_reload`, and store the received snapshot as `state.dev`. Use `hobel::dev_literal!(state.dev, "journal.gap", 12.0f32)` or `hobel::dev_literal!(state.dev, "journal.title", "Inbox")` directly in the view. Strings can hold hex colors. Numeric values need an explicit `f32`, `f64`, `i32`, `u32` or `usize` suffix. Use a unique stable string ID for each site. Keep sites outside other macros.

Only literal edits matching the compiled syntax and type bypass compilation. Editing a site ID or expression, changing structure or touching unregistered files uses the usual compile path. The previous view stays visible while you repair a syntax error in a registered file. With a connected full reload callback and registered literals, Rust-only changes needing a compiler first run `cargo check` with the application package, features and binary. The badge displays the first error until the next valid edit. This check does not cover link failures. Non-debug builds expand the macro to its fallback literal.

### Live edits on a device

With the same debug configuration and callback, use `hobel run -d android` or
`hobel run -d <serial>` on a USB-debugging device or emulator. Run `hobel devices`
to find its serial. The CLI builds the APK, compares its SHA-256 with the installed
base APK, and installs a replacement if needed. A session requires the installed digest to match. A fresh loopback
port and launch secret reach the app through the debug-only, DUMP-protected
activity alias. Root access is unnecessary. Keep the terminal open for logs.
Set `HOBEL_INSPECT_TOKEN` to a random 32-byte hex string before launch to enable
`hobel inspect --device android:<serial>` from a second terminal with the same token.
Ctrl-C detaches. The session removes only its own reverse mapping on exit.

On Windows, put the Kotlin command-line compiler and JDK on PATH and set
`ANDROID_HOME` to the SDK root. Set `HOBEL_ANDROID_UNOPTIMIZED_DEV=1` to use
Cargo's unoptimized development profile for faster initial builds.

On a Mac, `hobel run -d simulator` uses the booted iOS simulator's loopback
interface and keeps its console attached. A physical iPhone still needs a
paired USB bridge that forwards the same authenticated stream. Physical iOS
code patching is unsupported.

The mobile watcher checks up to 4 MiB of registered Rust sources in total.
A structural edit keeps the previous UI and requests a fresh `hobel run`.
Restart for changes outside registered inputs. Release builds skip this channel.

### Mobile literal sessions

For Android debug runs and the iOS Simulator, wait for the app to connect before editing registered Rust files. The CLI compares their contents and file metadata with the snapshot from before packaging. If the sources changed or became unavailable, the CLI closes the reload channel and asks you to rerun `hobel run`. No overrides from the stale session are sent. Keep all registered files beneath the directory containing `Hobel.toml`. The CLI checks each resolved literal path again on every read.

## Inspect a running app

```sh
hobel inspect --tap key:save --settle --screenshot saved.png
hobel inspect --tap key:menu --burst motion.png --frames 12 --duration-ms 500
hobel inspect --gestures --swipe 240,160,40,160 --duration-ms 250
```

Start a debug or tooling desktop app with `HOBEL_INSPECT=1`. On Unix, omit `--socket` to discover a single socket in `XDG_RUNTIME_DIR`, or `/tmp` when it is unset. If several exist, pass the path with `--socket`; the primary socket is `hobel-inspect-<pid>.sock`, and other windows use `hobel-inspect-<pid>-<slot>.sock`.

On non-Unix platforms, pass the app's loopback port as `--socket <port>` and set `HOBEL_INSPECT_TOKEN` to the token printed on the app's stderr.

### Open the native inspector

Run `hobel inspect --ui` with the same connection options as a JSON query. For a quick test, launch `cargo run -p hello` with `HOBEL_INSPECT=1` and attach from a second terminal. On Windows, set `HOBEL_INSPECT_TOKEN` in that terminal and run `hobel inspect --ui --socket <port>`. Keep the token private.

- Click the switch in the captured image or select it in the tree. The right pane shows its path, Rust source location when available, box model, style, accessibility properties, paint reuse and active springs. Picking uses the current target. Choose **Capture** after a resize or interaction to refresh the image and tree. Moving targets can change between readback and the tree query.
- Under **Style**, choose a swatch or enter a hex color to preview one fill in the target. **Copy diff** copies a Rust builder change. **Reset** or closing the inspector clears the override. The app’s source, state and motion tracks stay untouched.
- Choose **Record**, toggle the switch in Hello and choose **Stop**. Select a bar to see the frame cause, timings and work counts. Use **+** and **−** to zoom. The ring holds up to 240 frames or 8 MiB. With encoded frame reporting enabled, match the displayed sequence to the same window’s `hobel-perf` samples.
- Drag **Motion** from 0.1× to 1×. **Layout** outlines changed target rectangles in cyan. **Repaint** tints rebuilt nodes orange. Flashes cover the first 4,096 nodes and stay until another paint or reset. The inspector captures once on open and on request. It never schedules a continuous redraw.

### Drive the app from the terminal

Use the keys from `--snapshot` or find controls with `--query 'role:button:Save'`. Taps accept a key, selector, or `x,y` in logical points. Add more actions in argument order or run a JSON flow with `--script`. `--settle` waits for the app to become idle before the screenshot.

An image burst starts before the actions and ends after `--duration-ms` (default 1000 ms) of additional recording. Use `.png` for a contact sheet or a directory for numbered PNGs and a timing manifest. `--crop x,y,w,h` applies to both screenshots and bursts.

Use `--gestures` to see why a drag took a tap or a scroll won. Recording starts before the actions. With no actions, interact with the app during `--duration-ms` (default 1000). The log keeps the latest 512 events and counts earlier ones in `dropped`. Match `source`, `pointer` and `id` within a gesture. `Accepted` or `LastStanding` names the winner. `Slop` marks the movement threshold. A mouse press only enters the arena when it moves over a competing drag handler.

Combine `--gestures` with `--record` to compare `gestures.events[].t` and `query[].t` in milliseconds on the app clock. Gesture recording works even when no frame is drawn.

For timing data without images, use `--record <1..240>` or read already recorded timings with `--frames` (no count argument). Temporary controls (`--highlight`, `--hover`, `--motion-scale`) reset on disconnect. Run `hobel inspect --help` for all options.

See [Android](../../ANDROID.md#inspect-a-running-debug-app) and [iOS](../../IOS.md#inspect-a-running-debug-app) for mobile attachment.

## Live TSX/JSX preview

```sh
hobel preview examples/preview-wizard --theme fluent --viewport split --answers answers.jsonl
hobel preview ./round1 --widgets ./my-widgets.tsx --host 0.0.0.0 --port 4173
hobel preview ./round1 --player my-custom-player --player-manifest Cargo.toml
hobel preview --catalog
```

- Compiles the reusable `hobel-preview` WASM player once and caches it locally; saving any `.tsx`/`.jsx`/`.ts`/`.js` file pushes the updated bundle over SSE (`EventSource('/api/events')`) in milliseconds without restarting the GPU renderer or losing host-owned `textInput`/`textArea` drafts.
- Built-in widgets cover `hobel-kit`, `hobel-theme-opencode`, `hobel-fluent`, `hobel-islands`, Markdown, Mermaid, and Charts. Add custom TSX components via `--widgets <file>` (imported as `@hobel/widgets`) or custom Rust widgets & themes by building a thin crate on `hobel-preview` (`PreviewApp::with_widget` / `with_theme`) and passing `--player <pkg>`.
- Calling `await require("@hobel/preview").submit(payload)` appends a timestamped JSONL record to `--answers` (`POST /api/answers`).

### Render a preview without a server

```sh
hobel preview examples/preview-surfaces --entry screen.tsx --snapshot pictures \
  --size 390x844@3 --size 1440x900 --dark --state empty --tree --json
```

Each size is in points. The first PNG is 1170×2532 pixels. The shorter side below 600 points selects the phone preset, including its safe area. The default is a light 1440×900 desktop at 1×. Scripts read the named state with `preview.state()`.

`--json` prints one object, not an event stream. `pictures` lists `path`, `size`, pixel `width` and `height`, plus `tree` when requested. Each tree entry contains `key_path`, `tag`, `[left, top, width, height]` in points, `text` and `source` (file, one-based line and UTF-16 column). `findings` identifies overflow, missing labels, phone controls under 44 points, text contrast below 4.5:1, script errors, misspelled tags and props, and missing list keys. The command exits 0 if it wrote any picture, 1 if it wrote none.

Contrast findings name the rendered text and background colours, say which is unknown or flag invisible text. They include widget labels but skip disabled controls. Use `file`, `line`, `key_path` and `size` to find the label. Add `--tree` to see [measured colours and ratios](../hobel-preview/README.md#render-a-snapshot) on passing labels too.

Snapshots use the native offscreen renderer, not a browser or Cargo child. On Ubuntu without a GPU, install `mesa-vulkan-drivers` and `libvulkan1`. Windows can use D3D12 WARP. The `snapshot` feature is on by default; `--no-default-features` builds a CLI without preview rendering.

### Drive a preview from another program

```sh
hobel preview examples/preview-wizard --bundles-only --port 0 --json
```

`--bundles-only` runs the compiler in the CLI process without Cargo, a player or a browser.
`--json` implies this mode. Stdout contains one event per line, starting with the actual port
and the first bundle, then one bundle per reload:

```jsonl
{"event":"listening","port":49152}
{"event":"bundle","rev":1,"errors":0}
{"event":"bundle","rev":2,"errors":1}
```

Open `GET /api/events` on that port. Its `connected` event carries the current `rev`;
fetch `GET /api/bundle` if you don't have that revision. Each `reload` event contains
the entire next bundle. These are the only two routes. Stop with Ctrl+C or SIGTERM.

`errors` counts failed files in stdout events. In the bundle it's a map, for example
`{"screens/a.tsx":{"line":2,"column":16,"message":"Unexpected token"}}`.
Positions start at one, or are null for a file-wide error. Other scripts still appear
in `bytecode`, and `.toml`, `.json` and `.md` text in `files`. The player uses `error`
for the first diagnostic; headless bundles leave it null so other screens can load.

For a single build, use `hobel preview examples/preview-wizard --emit-bundle preview.bundle --no-watch`.
It writes the same JSON without opening a port. Keep the output outside the input directory.
`hobel --version --json` reports `version`, `rev` (full Git revision, or null if unavailable)
and `format` (the bundle format number).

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
bin = "my-app"
features = []
mode = "auto"            # auto | hot | restart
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

### Android launcher and alarms

Add app resources and opt in to launcher entries in `Hobel.toml`:

```toml
[app]
schemes = ["myapp"]

[[build.android.shortcuts]]
id = "new"
label = "@string/new_session"
icon = "@drawable/ic_new_session"
url = "myapp://home/new"

[[build.android.widgets]]
id = "sessions"
label = "@string/recent_sessions"
empty = "@string/open_app"
url = "myapp://home/list"
```

Place the named resources in the app's Android resources. IDs are unique within each kind and match `[a-z][a-z0-9_]{0,47}`. Labels and empty text must be `@string` references; icons must be `@drawable` or `@mipmap` references. Routes use the first configured scheme. The launcher activity must handle these routes; a custom manifest must provide a matching `VIEW` filter.

All entries and capabilities are off by default. Set `alarms = true` for reminders and additionally `exact_alarms = true` for exact reminders. Set `alarm_clock = true` for an independent alarm clock; it does not require the reminder options. `full_screen_alarms = true` requires `alarm_clock` and is for qualifying alarm apps. Android controls access to exact alarms and full-screen presentation; Play distribution may require declarations for these capabilities.

`hobel run -d android`, `hobel build apk` and `hobel build aab` apply the same configuration. The direct Android script does not read `Hobel.toml`: pass each entry as JSON with repeatable `--app-shortcut` or `--home-widget`, and select capabilities with `--alarms`, `--exact-alarms`, `--alarm-clock` and `--full-screen-alarms`.

## Bundling dependency assets and native code

`hobel build` reads optional Cargo package metadata for the selected app and
its transitive runtime dependencies. An example build includes direct dev
dependencies too. Android and iOS `hobel run` use the same packaging path.
Each crate can declare the parts it needs in its own `Cargo.toml`.

```toml
[package.metadata.hobel.assets]
"camera.icon" = "images/camera.png"

[package.metadata.hobel.android]
permissions = ["CAMERA"]
deny_permissions = ["READ_CONTACTS"]
min_sdk = 28
kotlin_src = ["android/src"]
gradle = ["org.example:bridge:1.0"]

[package.metadata.hobel.ios]
swift_src = ["ios/Camera.swift"]
frameworks = ["AVFoundation"]

[package.metadata.hobel.ios.plist]
NSCameraUsageDescription = "Scan a barcode"
```

Paths must resolve inside the declaring package. Include these files when
publishing the crate. Use globally unique asset IDs. Builds fail on duplicate
IDs, conflicting permission requests, conflicting Gradle versions or conflicting
plist values. The highest Android SDK requirement wins. An explicitly lower
`[build.android].min_sdk` in `Hobel.toml` or a lower custom Android manifest
minimum causes an error. Qualify permissions outside `android.permission`.

The optional Gradle list contains fixed Maven coordinates (replace the example
with a published module). It requires `gradle` on PATH and resolves JVM JARs
from Google and Maven Central for Kotlin compilation and D8. AAR resources
require an Android Gradle app. Swift sources are individual files compiled
together with the Apple SDK. Extra plist entries are strings with identifier
keys and cannot replace generated keys. Review dependency permissions and
native code before distribution. If Android `run` automatically selects a
device, discovery includes both supported ABIs. Set `[build.android].abis`
to a single ABI to restrict discovery for a device-specific bridge.

The version 1 `manifest.json` maps each logical ID to a BLAKE3 hex filename
under `blake3`. Equal contents share a file beside the manifest. Desktop
profile and web output directories use `hob-assets/<package>/`. Android
uses `assets/hob-assets/`, macOS uses `Contents/Resources/hob-assets/` and
iOS uses `hob-assets/` in the app bundle. Read assets off the UI thread.
