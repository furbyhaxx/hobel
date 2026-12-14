//! Help text topics for `hobel` and `cargo hobel`.

pub fn help_text(topic: Option<&str>) -> &'static str {
    match topic {
        Some("create") => "Create a new Hobel application project with `Hobel.toml` and pinned dependencies.

Usage:
  hobel create <path> [options]

Options:
  --name <pkg>                 Override Cargo package name (defaults to directory name)
  --app-id <id>                Override reverse-DNS bundle/application ID in Hobel.toml
  --platforms <a,b,...>        Comma-separated platforms: desktop,android,web,ios (default: desktop)
  --rev <rev>                  Pin a specific Hobel git revision (defaults to upstream `dev`)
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
        Some("screenshot") => "Render a headless PNG screenshot and/or dump the accessibility/element tree.

Usage:
  hobel screenshot [-o <out.png>] [--scene <name>] [--size <WxH>] [--tree] [--script <path>]
",
        Some("inspect") => "Inspect a running desktop or mobile debug app.

Usage:
  hobel inspect [--socket <path|port> | --device <serial|id> [--port <port>]] [--token <token>]
                [--snapshot | --pick <x,y> | --frames | --record <frames>]
                [--highlight <key>] [--hover <key>] [--motion-scale <0.1..1>]
                [--duration-ms <0..59000>]

Print JSON. --snapshot is the default unless only temporary controls are given.
--record captures 1..240 frames. Controls and recording last --duration-ms
(default 1000); controls reset on disconnect. --frames reads retained frames.
Unix can discover one desktop socket in XDG_RUNTIME_DIR (or /tmp).
For TCP, pass --socket <port> and HOBEL_INSPECT_TOKEN (or --token).
For mobile, --device (also -d) uses an adb or iOS USB tunnel, or simulator
loopback. --port defaults to 19847. Launch the app with the same port and token.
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
  screenshot        Render a headless PNG screenshot or dump the element tree
  inspect           Inspect a running local Hobel app
  skill             List or install Hobel's bundled Agent Skills (`hobel`, `hobel-*`)
  completions       Print shell completions (`bash`, `zsh`, `fish`, `powershell`)
  help [command]    Show help for a command

Flags:
  -h, --help        Show help
  -V, --version     Show version and pinned Hobel revision
",
    }
}
