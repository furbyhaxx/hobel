//! Help text topics for `hobel` and `cargo hobel`.

use super::{Command, ShellKind};
use crate::CliError;

pub fn help_text(topic: Option<&str>) -> &'static str {
    match topic {
        Some("create") => "Create a Hobel app that already has navigation, screens, saving, scenes and tests.

Usage:
  hobel create <path> [options]

Options:
  --name <pkg>                 Override Cargo package name (defaults to directory name)
  --app-id <id>                Override reverse-DNS bundle/application ID in Hobel.toml
  --platforms <a,b,...>        Comma-separated platforms: desktop,android,web,ios (default: all)
  --rev <rev>                  Pin a specific Hobel revision (defaults to the CLI's published revision)
  --git <url>                  Use a custom Hobel git URL or mirror
  --path <hobel-dir>           Depend on a local Hobel checkout instead of git
  --force                      Write into a non-empty target directory
  --no-git                     Do not run `git init` in the new project
  --no-lockfile                Do not run `cargo generate-lockfile` after creating the project
  --with-skill                 Install embedded Hobel agent skills into `.agents/skills/` (+ `.claude/skills` symlink)
  -h, --help                   Show this help message
",
        Some("run") => "Run a Hobel application on desktop (hot reload), web (built-in dev server), Android, or iOS.

Usage:
  hobel run [-d <device>] [options] [-- <app-args>...]

Devices (-d / --device):
  desktop                      Native desktop window with guarded live hot patching (default)
  web                          Watch-rebuild WebAssembly and serve on localhost HTTP server
  android | <adb-serial>       Build, install, launch APK, and stream device logs
  ios | <sim-udid>             Build, install, and launch on iOS Simulator (macOS host)

Android shortcuts, widgets and alarms are configured in Hobel.toml.

Options:
  -d, --device <target>        Target device or platform (default: desktop)
  --hot / --restart            Shortcut for --mode hot or --mode restart
  --mode <auto|hot|restart>    Desktop dev loop mode (default: auto)
  --mobile[=<phone|tablet>]    Desktop mobile preview (390x844 phone or 820x1180 tablet, F8 keyboard)
  --flavor <name>              Apply `[flavors.<name>]` from Hobel.toml
  --define <KEY=VALUE>         Set compile-time `HOBEL_DEFINE_<KEY>` environment variable (repeatable)
  --debug / --release / --perf Select build profile (or `--profile <name>`)
  --port <port>                Desktop hot-patch devserver port (default: 18745)
  --web-port <port>            Web localhost HTTP server port for `-d web` (default: 8080)
  --open                       Open default browser automatically when running `-d web`
  --patch <glob>               Source globs eligible for live fn-body patching (repeatable)
  --interactive[=<bool>]       Enable or disable dx interactive TUI (default: auto on TTY)
  --no-interactive             Disable dx interactive TUI
  --manifest-path <Cargo.toml> Path to Cargo.toml
  -p, --package <name>         Cargo package name
  --bin <name>                 Binary target name
  --example <name>             Example target name
  -F, --features <a,b>         Extra Cargo features (repeatable or comma-separated)
  --no-default-features        Disable default Cargo features
  -j, --jobs <n>               Cargo build jobs
  --target-dir <dir>           Override Cargo target directory
  -h, --help                   Show this help message
",
        Some("build") => "Build a Hobel application artifact for desktop, web, Android, macOS, or iOS.

Usage:
  hobel build <desktop|web|apk|aab|macos|ios|ipa> [options]

Android shortcuts, widgets and alarms are configured in Hobel.toml.

Options:
  --release / --debug / --perf Select optimization profile (or `--profile <name>`)
  --flavor <name>              Apply `[flavors.<name>]` from Hobel.toml
  --build-name <semver>        Override human-readable app version
  --build-number <int>         Override integer build/version code
  --define <KEY=VALUE>         Set compile-time `HOBEL_DEFINE_<KEY>` environment variable (repeatable)
  --abi <arm64-v8a|x86_64|all> Android target ABI
  --opt                        Run `wasm-opt -Oz` on web release builds
  --no-html                    Skip index.html generation for web builds
  --names                      Keep function names in release wasm for profiling
  --out <dir>                  Output directory
  --manifest-path <Cargo.toml> Path to Cargo.toml
  -p, --package <name>         Cargo package name
  --bin <name>                 Binary target name
  --example <name>             Example target name
  -F, --features <a,b>         Extra Cargo features
  --no-default-features        Disable default Cargo features
  -j, --jobs <n>               Cargo build jobs
  --target-dir <dir>           Override Cargo target directory
  -h, --help                   Show this help message
",
        Some("install") => "Install a previously built Hobel artifact onto Android, iOS Simulator, or ~/Applications.

Usage:
  hobel install [-d <android|macos|ios|serial>] [--apk <path> | --bundle <path>] [--release] [--flavor <name>]
",
        Some("devices") => "List all available targets (desktop, web, connected Android ADB devices, iOS Simulators).

Usage:
  hobel devices
",
        Some("emulators") => "List or launch Android AVDs and iOS Simulators.

Usage:
  hobel emulators [--launch <id>]
",
        Some("logs") => "Stream device logs (defaults to the `Hobel` logcat tag).

Usage:
  hobel logs [-d <adb-serial>] [-- <adb-logcat-args>...]
",
        Some("test") => "Run `cargo test` with strict Hobel paint-reuse verification (`HOBEL_PAINT_KEEP_STRICT=1`).

Usage:
  hobel test [--headless] [--no-strict] [cargo-test-options...] [-- <test-binary-args>...]
",
        Some("check") => "Verify Hobel git/patch pins and run `cargo check` (plus optional static audit).

Usage:
  hobel check [--pins-only] [--audit] [options] [-- <cargo-args>...]
",
        Some("audit") => "Run static performance checks over a Hobel app's Rust sources.

Usage:
  hobel audit [--strict] [path]
",
        Some("doctor") => "Inspect Rust, `dx` hot reload, web, Android, iOS toolchains, and `Hobel.toml` + pins.

Usage:
  hobel doctor [--android] [--web] [--ios] [--manifest-path <Cargo.toml>]
",
        Some("clean") => "Clean Cargo build artifacts and Hobel staging folders (`target/web`, `target/android`, `target/ios`, hot mirror).

Usage:
  hobel clean [-p <package>] [--target-dir <dir>] [--manifest-path <Cargo.toml>]
",
        Some("screenshot") => "Render a headless PNG or capture a running debug app.

Usage:
  hobel screenshot [-o <out.png>] [--scene <name>] [--size <WxH>] [--tree] [--script <path>]
  hobel screenshot [-o <out.png>] [-d | --device <serial|id> [--port <port>] | --socket <path|port>]
                   [--token <token>]

Use --device or --socket for live capture. The default output is screenshot.png.
",
        Some("review") => "Build once and review the app's scenes across devices and themes.

Usage:
  hobel review [options]

  --scenes <a,b>             Default: default plus all named scenes
  --devices <list>           Default: phone,tablet,desktop (1280x800)
  --themes <list>            Default: light,dark
  -o, --out <dir>            Replace prior review artifacts here (default: target/hobel-review)
  --strict                   Fail on warnings too; errors always exit 1
  --json                     Print report.json to stdout
  --exe <path>               Use an existing debug or tooling-enabled binary; skip building
  --manifest-path <path>     Cargo.toml of the project to review
  -p, --package <name>       Workspace member
  --bin <name> | --example <name>
  -F, --features <list>      Additional Cargo features
  --no-default-features      Disable Cargo default features
  --flavor <name>            Apply a Hobel.toml flavor
",
        Some("inspect") => "Inspect, drive, or capture a running desktop or mobile debug app.

Usage:
  hobel inspect [--socket <path|port> | --device <serial|id> [--port <port>]] [--token <token>]
                [query] [controls] [actions] [capture]

Queries (choose one; --snapshot is the default without another operation):
  --ui                        Open the native inspector (connection options only)
  --snapshot                  Read the current tree as JSON
  --pick <x,y>                Read the node at a point
  --query <spec>              Find elements by key, text, or role
  --record <1..240>           Record frame timings and read them back
  --frames                    Read retained timings (no count argument)

Controls:
  --highlight <key>           Highlight a keyed element until disconnect
  --hover <key>               Hover a keyed element until disconnect
  --motion-scale <0.1..1>     Change animation speed until disconnect
  --duration-ms <0..59000>   Recording or control hold (default 1000); also sets swipe duration

Actions (run in argument order on one connection):
  --tap <target>             --double-tap <target>
  --tap-text <text>          --tap-role <role[:name]>
  --swipe <x1,y1,x2,y2>      --steps <1..120> (default 10; default swipe duration 250 ms)
  --scroll <x,y,dx,dy>       --type <text>       --key <combo> (e.g. ctrl+a)
  --action <action>          --target <spec>    --value <value> (for set_value)
  --script <file.json>       Run a JSON array of steps
  --settle [timeout_ms]      --settle-ms <ms>    Wait for idle (default 5000 ms)

Targets are x,y or a selector: key:<key>, text:<text>, role:<role>[:<name>],
or a bare key. Coordinates are logical points. Accessibility actions are click,
focus, blur, set_value, increment, decrement, scroll_into_view, expand, collapse.

Capture:
  --gestures                 Record gesture contenders, winners and cancellations
  --screenshot <path>        --snap <path>      Save a live PNG after the actions
  --crop <x,y,w,h>           Crop in logical points
  --burst <path>             Capture during actions; .png makes a strip, otherwise a directory
  --frames <1..60>           Max burst frames (default 12)
  --cols <1..16>             Strip columns (default 4)
  --gap <0..64>              Strip gutter in pixels (default 4)

Unix can discover one desktop socket in XDG_RUNTIME_DIR (or /tmp).
For TCP, pass --socket <port> and HOBEL_INSPECT_TOKEN (or --token).
For mobile, --device (also -d) uses an adb or iOS USB tunnel, or simulator
loopback. --port defaults to 19847. Launch the app with the same port and token.
",
        Some("preview") => "Serve or run a zero-recompile Hobel GPU UI preview from TSX/JSX/TS/JS scripts.

Usage:
  hobel preview [dir|file] [options]

Options:
  --entry <file>               Entry script file (default: auto-detect init.tsx/jsx/ts/js)
  --host <addr>                HTTP bind address (default: 127.0.0.1; use 0.0.0.0 for LAN)
  -p, --port <port>            HTTP port (default: 4173; 0 for OS-assigned)
  --theme <name>               Theme: kit, opencode, fluent, islands, islands-navy, islands-slate, or custom
  --dark / --light             Force dark or light color scheme
  --viewport <mode>            Initial viewport: desktop, phone, or split (default: desktop)
  --frameless                  Hide preview toolbar chrome
  --title <text>               Override preview title
  --answers <path>             JSONL file for preview.submit() records (default: <dir>/answers.jsonl)
  --widgets <file>             Extra TSX/JSX widget module imported as `@hobel/widgets` (repeatable)
  --player <pkg>               Custom Rust player crate built on `hobel-preview` (cached once as WASM)
  --player-manifest <Cargo>    Manifest path for `--player` or custom Hobel checkout
  --player-dir <dir>           Prebuilt WASM player directory (contains app.js + app_bg.wasm)
  --desktop                    Launch native desktop preview window instead of browser WASM
  --open                       Open default browser automatically
  --catalog                    Print machine-readable JSON catalog of all widgets and themes
  --rebuild-player             Force rebuild of the cached WASM player
  --bundles-only               Serve only /api/bundle and /api/events without building a player
  --snapshot <out-dir>         Render PNGs offscreen without a server or player (default feature snapshot)
  --size WxH[@dpr]             Logical size and scale, repeat for several PNGs (default: 1440x900@1)
  --state <name>               Snapshot state returned by preview.state()
  --tree                       Include snapshot elements with bounds, text and source positions
  --json                       Print one snapshot report, or JSON lines in server mode (implies --bundles-only there)
  --emit-bundle <file>         With --no-watch, write one bundle and exit without starting a server
  --no-watch                   Disable live file watching
  -h, --help                   Show this help message
",
        Some("skill") => "List or install Hobel's embedded Agent Skills (`hobel` hub + `hobel-*` satellites).

Usage:
  hobel skill list
  hobel skill install [--dir <path> | --global] [--only <name,name,...>] [--claude-symlink]

Options:
  --dir <path>                 Install copies into a custom skills directory (default: ./.agents/skills)
  --global                     Install copies into ~/.agents/skills (portable across shared home/network mounts)
  --only <a,b,...>             Install only the named skills (default: all embedded skills)
  --claude-symlink             Also link .claude/skills -> ../.agents/skills for Claude Code
  -h, --help                   Show this help message
",
        Some("completions") => "Print shell completion script for `hobel` and `cargo-hobel`.

Usage:
  hobel completions <bash|zsh|fish|powershell>
",
        _ => "Hobel CLI — verb-first cross-platform workflow for Hobel applications (`hobel` / `cargo hobel`).

Usage:
  hobel <command> [options]
  cargo hobel <command> [options]

Commands:
  create <path>     Create a new Hobel project with `Hobel.toml` and pinned dependencies
  run               Run the app on desktop (hot reload), web, Android, or iOS (`-d <device>`)
  build <target>    Build `desktop`, `web`, `apk`, `aab`, `macos`, `ios`, or `ipa`
  install           Install a built app onto Android, iOS Simulator, or ~/Applications
  devices           List connected and built-in target devices
  emulators         List or launch Android AVDs and iOS Simulators
  logs              Stream device logs
  test              Run Cargo tests with strict Hobel checks
  check             Verify Hobel git/[patch.crates-io] pins and run `cargo check`
  audit             Run static performance heuristics over Rust sources
  doctor            Diagnose local Rust, `dx`, web, Android, and iOS toolchains
  clean             Clean Cargo and Hobel build staging directories
  screenshot        Render a headless PNG or capture a running app
  review            Render scene contact sheets and lint layout, contrast and accessibility
  inspect           Inspect, capture, or drive a running Hobel app
  preview [path]    Serve live GPU UI preview from TSX/JSX scripts with SSE hot reload
  skill             List or install Hobel's bundled Agent Skills (`hobel`, `hobel-*`)
  completions       Print shell completions (`bash`, `zsh`, `fish`, `powershell`)
  help [command]    Show help for a command

Flags:
  -h, --help        Show help
  -V, --version     Show version and pinned Hobel revision; add --json for full rev and bundle format
",
    }
}

pub(super) fn parse_completions(args: &[String]) -> Result<Command, CliError> {
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(Command::Help(Some("completions".to_string())));
    };
    if matches!(first, "-h" | "--help") {
        return Ok(Command::Help(Some("completions".to_string())));
    }
    if args.len() > 1 {
        return Err(CliError::usage(format!(
            "unexpected extra argument for `hobel completions`: {}",
            args[1]
        )));
    }
    Ok(Command::Completions(ShellKind::parse(first)?))
}
