//! Argument parser and help text for the `hobel` CLI.

use std::path::PathBuf;

use crate::CliError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevMode {
    Auto,
    Hot,
    Restart,
}

impl DevMode {
    pub fn parse(value: &str) -> Result<Self, CliError> {
        match value {
            "auto" => Ok(Self::Auto),
            "hot" => Ok(Self::Hot),
            "restart" => Ok(Self::Restart),
            other => Err(CliError::usage(format!(
                "invalid --mode '{other}'; expected one of: auto, hot, restart"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Hot => "hot",
            Self::Restart => "restart",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewArgs {
    pub target: PathBuf,
    pub name: Option<String>,
    pub rev: Option<String>,
    pub git: Option<String>,
    pub hobel_path: Option<PathBuf>,
    pub force: bool,
    pub no_git: bool,
    pub no_lockfile: bool,
    pub android: bool,
    pub web: bool,
}

/// Mobile preview preset forwarded to the app by `hobel dev --mobile [phone|tablet]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobilePreview {
    Phone,
    Tablet,
}

impl MobilePreview {
    pub fn parse(value: &str) -> Result<Self, CliError> {
        match value {
            "phone" => Ok(Self::Phone),
            "tablet" => Ok(Self::Tablet),
            other => Err(CliError::usage(format!(
                "invalid --mobile '{other}'; expected one of: phone, tablet"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Phone => "phone",
            Self::Tablet => "tablet",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevArgs {
    pub manifest_path: Option<PathBuf>,
    pub package: Option<String>,
    pub bin: Option<String>,
    pub features: Vec<String>,
    pub patch: Vec<String>,
    pub port: Option<u16>,
    pub mode: Option<DevMode>,
    pub interactive: Option<bool>,
    pub jobs: Option<usize>,
    pub target_dir: Option<PathBuf>,
    pub mobile: Option<MobilePreview>,
    pub app_args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckArgs {
    pub manifest_path: Option<PathBuf>,
    pub lock_path: Option<PathBuf>,
    pub hobel_manifest: Option<PathBuf>,
    pub wasm_bindgen_cli: Option<String>,
    pub pins_only: bool,
    pub cargo_args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorArgs {
    pub manifest_path: Option<PathBuf>,
    pub hobel_manifest: Option<PathBuf>,
    pub android: bool,
}

/// Android operation selected before forwarding its options to the packager.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AndroidAction {
    /// Build a signed APK or bundle.
    Build,
    /// Build, install, and launch an APK.
    Run,
    /// List ADB devices.
    Devices,
    /// Read device logs.
    Logcat,
}

impl AndroidAction {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::Run => "run",
            Self::Devices => "devices",
            Self::Logcat => "logcat",
        }
    }
}

/// Android command and its verbatim packager arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidArgs {
    /// Selected Android operation.
    pub action: AndroidAction,
    /// Options specific to the selected operation.
    pub args: Vec<String>,
}

/// Web command action (`hobel web build` or `hobel web dev`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebAction {
    Build,
    Dev,
}

/// Arguments for `hobel web build|dev`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebArgs {
    pub action: WebAction,
    pub manifest_path: Option<PathBuf>,
    pub package: Option<String>,
    pub example: Option<String>,
    pub features: Vec<String>,
    pub no_default_features: bool,
    pub out: Option<PathBuf>,
    pub opt: bool,
    pub dev: bool,
    pub watch: bool,
    pub no_html: bool,
    pub names: bool,
}

/// Arguments for `hobel audit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditArgs {
    pub path: Option<PathBuf>,
    pub strict: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    New(NewArgs),
    Dev(DevArgs),
    Check(CheckArgs),
    Doctor(DoctorArgs),
    Android(AndroidArgs),
    Web(WebArgs),
    Audit(AuditArgs),
    Help(Option<String>),
    Version,
}

/// Parses command-line arguments (including `argv[0]`).
/// When invoked as a Cargo subcommand (`cargo hobel ...`), strips the leading `"hobel"` token.
pub fn parse(argv: &[String]) -> Result<Command, CliError> {
    let mut slice = argv.get(1..).unwrap_or(&[]);
    if let Some(exe) = argv.first() {
        let stem = std::path::Path::new(exe)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        if stem == "cargo-hobel" && slice.first().is_some_and(|a| a == "hobel") {
            slice = &slice[1..];
        }
    }

    let Some(first) = slice.first().map(String::as_str) else {
        return Ok(Command::Help(None));
    };

    match first {
        "-h" | "--help" => Ok(Command::Help(None)),
        "help" => Ok(Command::Help(slice.get(1).cloned())),
        "-V" | "--version" | "version" => Ok(Command::Version),
        "new" => parse_new(&slice[1..]),
        "dev" => parse_dev(&slice[1..]),
        "check" => parse_check(&slice[1..]),
        "doctor" => parse_doctor(&slice[1..]),
        "android" => parse_android(&slice[1..]),
        "web" => parse_web(&slice[1..]),
        "audit" => parse_audit(&slice[1..]),
        other => Err(CliError::usage(format!(
            "unknown command '{other}'. Run `hobel --help` to see available commands."
        ))),
    }
}

fn next_value<'a>(args: &'a [String], i: &mut usize, flag: &str) -> Result<&'a str, CliError> {
    *i += 1;
    args.get(*i)
        .map(String::as_str)
        .ok_or_else(|| CliError::usage(format!("{flag} requires a value")))
}

fn split_flag(arg: &str) -> (&str, Option<&str>) {
    match arg.split_once('=') {
        Some((k, v)) if k.starts_with("--") => (k, Some(v)),
        _ => (arg, None),
    }
}

fn value_or_next<'a>(
    args: &'a [String],
    i: &mut usize,
    flag: &str,
    inline: Option<&'a str>,
) -> Result<&'a str, CliError> {
    match inline {
        Some(v) => Ok(v),
        None => next_value(args, i, flag),
    }
}

fn parse_new(args: &[String]) -> Result<Command, CliError> {
    let mut target: Option<PathBuf> = None;
    let mut name = None;
    let mut rev = None;
    let mut git = None;
    let mut hobel_path = None;
    let mut force = false;
    let mut no_git = false;
    let mut no_lockfile = false;
    let mut android = false;
    let mut web = false;

    let mut i = 0;
    while i < args.len() {
        let raw = args[i].as_str();
        let (flag, inline) = split_flag(raw);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("new".to_string()))),
            "--name" => name = Some(value_or_next(args, &mut i, "--name", inline)?.to_string()),
            "--rev" => rev = Some(value_or_next(args, &mut i, "--rev", inline)?.to_string()),
            "--git" => git = Some(value_or_next(args, &mut i, "--git", inline)?.to_string()),
            "--path" => {
                hobel_path = Some(PathBuf::from(value_or_next(args, &mut i, "--path", inline)?))
            }
            "--force" => force = true,
            "--no-git" => no_git = true,
            "--no-lockfile" => no_lockfile = true,
            "--android" => android = true,
            "--web" => web = true,
            "--mobile" => {
                android = true;
                web = true;
            }
            other if other.starts_with('-') => {
                return Err(CliError::usage(format!("unknown flag for `hobel new`: {other}")));
            }
            positional => {
                if target.is_some() {
                    return Err(CliError::usage(format!(
                        "unexpected extra argument for `hobel new`: {positional}"
                    )));
                }
                target = Some(PathBuf::from(positional));
            }
        }
        i += 1;
    }

    if hobel_path.is_some() && (rev.is_some() || git.is_some()) {
        return Err(CliError::usage(
            "--path cannot be combined with --rev or --git",
        ));
    }

    let Some(target) = target else {
        return Err(CliError::usage(
            "`hobel new` requires a project path or name (for example: `hobel new my-app`)",
        ));
    };

    Ok(Command::New(NewArgs {
        target,
        name,
        rev,
        git,
        hobel_path,
        force,
        no_git,
        no_lockfile,
        android,
        web,
    }))
}

fn parse_bool_flag(flag: &str, value: &str) -> Result<bool, CliError> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(CliError::usage(format!(
            "invalid {flag} '{other}'; expected true or false"
        ))),
    }
}

fn parse_dev(args: &[String]) -> Result<Command, CliError> {
    let mut opts = DevArgs {
        manifest_path: None,
        package: None,
        bin: None,
        features: Vec::new(),
        patch: Vec::new(),
        port: None,
        mode: None,
        interactive: None,
        jobs: None,
        target_dir: None,
        mobile: None,
        app_args: Vec::new(),
    };

    let mut i = 0;
    while i < args.len() {
        let raw = args[i].as_str();
        if raw == "--" {
            opts.app_args.extend(args[i + 1..].iter().cloned());
            break;
        }
        let (flag, inline) = split_flag(raw);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("dev".to_string()))),
            "--manifest-path" => {
                let v = value_or_next(args, &mut i, "--manifest-path", inline)?;
                opts.manifest_path = Some(PathBuf::from(v));
            }
            "-p" | "--package" => {
                let v = value_or_next(args, &mut i, "--package", inline)?;
                opts.package = Some(v.to_string());
            }
            "--bin" => {
                let v = value_or_next(args, &mut i, "--bin", inline)?;
                opts.bin = Some(v.to_string());
            }
            "-F" | "--features" => {
                let v = value_or_next(args, &mut i, "--features", inline)?;
                for feat in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    opts.features.push(feat.to_string());
                }
            }
            "--patch" => {
                let v = value_or_next(args, &mut i, "--patch", inline)?;
                opts.patch.push(v.to_string());
            }
            "--port" => {
                let v = value_or_next(args, &mut i, "--port", inline)?;
                let port = v.parse::<u16>().map_err(|_| {
                    CliError::usage(format!("invalid --port '{v}': expected 1..=65535"))
                })?;
                if port == 0 {
                    return Err(CliError::usage("invalid --port '0': expected 1..=65535"));
                }
                opts.port = Some(port);
            }
            "--mode" => {
                let v = value_or_next(args, &mut i, "--mode", inline)?;
                opts.mode = Some(DevMode::parse(v)?);
            }
            "--interactive" => {
                if let Some(v) = inline {
                    opts.interactive = Some(parse_bool_flag("--interactive", v)?);
                } else if let Some(next) = args.get(i + 1).map(String::as_str)
                    && matches!(next, "true" | "false")
                {
                    i += 1;
                    opts.interactive = Some(next == "true");
                } else {
                    opts.interactive = Some(true);
                }
            }
            "--no-interactive" => {
                if inline.is_some() {
                    return Err(CliError::usage("--no-interactive does not take a value"));
                }
                opts.interactive = Some(false);
            }
            "-j" | "--jobs" => {
                let v = value_or_next(args, &mut i, "--jobs", inline)?;
                let jobs = v.parse::<usize>().map_err(|_| {
                    CliError::usage(format!("invalid --jobs '{v}': expected positive integer"))
                })?;
                if jobs == 0 {
                    return Err(CliError::usage("invalid --jobs '0': expected positive integer"));
                }
                opts.jobs = Some(jobs);
            }
            "--target-dir" => {
                let v = value_or_next(args, &mut i, "--target-dir", inline)?;
                opts.target_dir = Some(PathBuf::from(v));
            }
            "--mobile" => {
                if let Some(v) = inline {
                    opts.mobile = Some(MobilePreview::parse(v)?);
                } else if let Some(next) = args.get(i + 1).map(String::as_str)
                    && matches!(next, "phone" | "tablet")
                {
                    i += 1;
                    opts.mobile = Some(MobilePreview::parse(next)?);
                } else {
                    opts.mobile = Some(MobilePreview::Phone);
                }
            }
            other => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel dev`: {other} (pass app arguments after `--`)"
                )));
            }
        }
        i += 1;
    }

    Ok(Command::Dev(opts))
}

fn parse_check(args: &[String]) -> Result<Command, CliError> {
    let mut opts = CheckArgs {
        manifest_path: None,
        lock_path: None,
        hobel_manifest: None,
        wasm_bindgen_cli: None,
        pins_only: false,
        cargo_args: Vec::new(),
    };

    let mut i = 0;
    while i < args.len() {
        let raw = args[i].as_str();
        if raw == "--" {
            opts.cargo_args.extend(args[i + 1..].iter().cloned());
            break;
        }
        let (flag, inline) = split_flag(raw);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("check".to_string()))),
            "--manifest-path" => {
                let v = value_or_next(args, &mut i, "--manifest-path", inline)?;
                opts.manifest_path = Some(PathBuf::from(v));
            }
            "--lock" => {
                let v = value_or_next(args, &mut i, "--lock", inline)?;
                opts.lock_path = Some(PathBuf::from(v));
            }
            "--hobel-manifest" => {
                let v = value_or_next(args, &mut i, "--hobel-manifest", inline)?;
                opts.hobel_manifest = Some(PathBuf::from(v));
            }
            "--wasm-bindgen-cli" => {
                let v = value_or_next(args, &mut i, "--wasm-bindgen-cli", inline)?;
                opts.wasm_bindgen_cli = Some(v.to_string());
            }
            "--pins-only" => opts.pins_only = true,
            other => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel check`: {other} (pass extra cargo flags after `--`)"
                )));
            }
        }
        i += 1;
    }

    Ok(Command::Check(opts))
}

fn parse_doctor(args: &[String]) -> Result<Command, CliError> {
    let mut opts = DoctorArgs {
        manifest_path: None,
        hobel_manifest: None,
        android: false,
    };

    let mut i = 0;
    while i < args.len() {
        let raw = args[i].as_str();
        let (flag, inline) = split_flag(raw);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("doctor".to_string()))),
            "--manifest-path" => {
                let v = value_or_next(args, &mut i, "--manifest-path", inline)?;
                opts.manifest_path = Some(PathBuf::from(v));
            }
            "--hobel-manifest" => {
                let v = value_or_next(args, &mut i, "--hobel-manifest", inline)?;
                opts.hobel_manifest = Some(PathBuf::from(v));
            }
            "--android" => opts.android = true,
            other => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel doctor`: {other}"
                )));
            }
        }
        i += 1;
    }

    Ok(Command::Doctor(opts))
}

fn parse_android(args: &[String]) -> Result<Command, CliError> {
    let action = match args.first().map(String::as_str) {
        None | Some("-h" | "--help") => return Ok(Command::Help(Some("android".to_string()))),
        Some("build") => AndroidAction::Build,
        Some("run") => AndroidAction::Run,
        Some("devices") => AndroidAction::Devices,
        Some("logcat") => AndroidAction::Logcat,
        Some(other) => return Err(CliError::usage(format!(
            "unknown Android command '{other}'; run `hobel android --help`"
        ))),
    };
    Ok(Command::Android(AndroidArgs { action, args: args[1..].to_vec() }))
}

fn parse_web(args: &[String]) -> Result<Command, CliError> {
    let action = match args.first().map(String::as_str) {
        None | Some("-h" | "--help") => return Ok(Command::Help(Some("web".to_string()))),
        Some("build") => WebAction::Build,
        Some("dev") => WebAction::Dev,
        Some(other) => {
            return Err(CliError::usage(format!(
                "unknown web command '{other}'; expected 'build' or 'dev' (run `hobel web --help`)"
            )));
        }
    };

    let mut opts = WebArgs {
        action,
        manifest_path: None,
        package: None,
        example: None,
        features: Vec::new(),
        no_default_features: false,
        out: None,
        opt: false,
        dev: action == WebAction::Dev,
        watch: action == WebAction::Dev,
        no_html: false,
        names: false,
    };

    let rest = &args[1..];
    let mut i = 0;
    while i < rest.len() {
        let raw = rest[i].as_str();
        let (flag, inline) = split_flag(raw);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("web".to_string()))),
            "--manifest-path" => {
                let v = value_or_next(rest, &mut i, "--manifest-path", inline)?;
                opts.manifest_path = Some(PathBuf::from(v));
            }
            "-p" | "--package" => {
                let v = value_or_next(rest, &mut i, "--package", inline)?;
                opts.package = Some(v.to_string());
            }
            "--example" => {
                let v = value_or_next(rest, &mut i, "--example", inline)?;
                opts.example = Some(v.to_string());
            }
            "-F" | "--features" => {
                let v = value_or_next(rest, &mut i, "--features", inline)?;
                for feat in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    opts.features.push(feat.to_string());
                }
            }
            "--no-default-features" => opts.no_default_features = true,
            "--out" => {
                let v = value_or_next(rest, &mut i, "--out", inline)?;
                opts.out = Some(PathBuf::from(v));
            }
            "--opt" => opts.opt = true,
            "--dev" => opts.dev = true,
            "--watch" => opts.watch = true,
            "--no-html" => opts.no_html = true,
            "--names" => opts.names = true,
            other => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel web`: {other}"
                )));
            }
        }
        i += 1;
    }

    Ok(Command::Web(opts))
}

fn parse_audit(args: &[String]) -> Result<Command, CliError> {
    let mut path: Option<PathBuf> = None;
    let mut strict = false;

    let mut i = 0;
    while i < args.len() {
        let raw = args[i].as_str();
        match raw {
            "-h" | "--help" => return Ok(Command::Help(Some("audit".to_string()))),
            "--strict" => strict = true,
            other if other.starts_with('-') => {
                return Err(CliError::usage(format!(
                    "unknown flag for `hobel audit`: {other}"
                )));
            }
            positional => {
                if path.is_some() {
                    return Err(CliError::usage(format!(
                        "unexpected extra argument for `hobel audit`: {positional}"
                    )));
                }
                path = Some(PathBuf::from(positional));
            }
        }
        i += 1;
    }

    Ok(Command::Audit(AuditArgs { path, strict }))
}

pub fn help_text(topic: Option<&str>) -> &'static str {
    match topic {
        Some("new") => "Create a new Hobel application project.

Usage:
  hobel new <path> [options]

Options:
  --name <pkg>        Override Cargo package name (defaults to directory name)
  --rev <rev>         Pin a specific Hobel git revision (defaults to upstream `dev`)
  --git <url>         Use a custom Hobel git URL or mirror
  --path <hobel-dir>   Depend on a local Hobel checkout instead of git
  --android           Include a Rust cdylib and Android manifest, alongside the desktop app
  --web               Include a wasm32 cdylib + wasm_bindgen(start) entrypoint for `hobel web`
  --mobile            Enable both --android and --web for Desktop + Android + Web starter
  --force             Write into a non-empty target directory
  --no-git            Do not run `git init` in the new project
  --no-lockfile       Do not run `cargo generate-lockfile` after creating the project
  -h, --help          Show this help message
",
        Some("dev") => "Run a Hobel application with guarded live hot reload (or watch-and-restart fallback).

Usage:
  hobel dev [options] [-- <app-args>...]

Options:
  --manifest-path <Cargo.toml>  Path to the app's Cargo.toml (auto-detected by default)
  -p, --package <name>          Cargo package name
  --bin <name>                  Binary target name
  -F, --features <a,b>          Extra Cargo features (repeatable or comma-separated)
  --patch <glob>                Relative source globs eligible for live fn-body patching (repeatable)
  --port <port>                 Devserver port for dx hot patching (default: 18745)
  --mode <auto|hot|restart>     Dev loop mode (default: auto)
  --interactive[=<bool>]        Enable or disable dx interactive TUI (default: auto on TTY)
  --no-interactive              Disable dx interactive TUI (alias for --interactive=false)
  -j, --jobs <n>                Cargo build jobs (default: HOBEL_DEV_JOBS / CARGO_BUILD_JOBS / 2)
  --target-dir <dir>            Override Cargo target directory (default: <workspace>/target)
  --mobile[=<phone|tablet>]     Preview in mobile mode (phone 390x844 or tablet 820x1180, touch, safe area, F8 keyboard)
  -h, --help                    Show this help message

Environment:
  HOBEL_DX                       Explicit path to a custom/patched `dx` binary (relaxes exact 0.7.10 pin)
  HOBEL_DX_UNPINNED=1            Accept any Dioxus CLI version on PATH (still skips Deno `dx`)
  HOBEL_DEV_TARGET_DIR           Default override for --target-dir

Configuration:
  Defaults can be stored in `hobel.toml` under `[dev]` or in `Cargo.toml` under
  `[package.metadata.hobel.dev]` (keys: patch, features, bin, package, port, mode, interactive).
",
        Some("check") => "Verify Hobel git/patch pins and run `cargo check`.

Usage:
  hobel check [options] [-- <cargo-args>...]

Options:
  --manifest-path <Cargo.toml>  Path to Cargo.toml (auto-detected by default)
  --lock <Cargo.lock>           Path to Cargo.lock (defaults to workspace Cargo.lock)
  --hobel-manifest <Cargo.toml>  Hobel root Cargo.toml to read required [patch.crates-io] from
  --wasm-bindgen-cli <version>  Verify Cargo.lock's wasm-bindgen matches this CLI version
  --pins-only                   Validate Hobel pins only; skip `cargo check`
  -h, --help                    Show this help message
",
        Some("doctor") => "Inspect local toolchain, `dx` hot-reload readiness, and current project configuration.

Usage:
  hobel doctor [options]

Options:
  --manifest-path <Cargo.toml>  Path to a Hobel app's Cargo.toml
  --hobel-manifest <Cargo.toml>  Hobel root Cargo.toml to check [patch.crates-io] against
  --android                    Require a working Android toolchain (otherwise advisory)
  -h, --help                    Show this help message
",
        Some("android") => "Build and run Android apps without Gradle.

Usage:
  hobel android build [crate-path] [options]
  hobel android run [crate-path] [options]
  hobel android devices
  hobel android logcat [-s SERIAL] [-- <adb-logcat-args>...]

Examples:
  hobel android build --abi all --release
  hobel android run --manifest-path my-app/Cargo.toml -s emulator-5554
  hobel android logcat -- -d -s Hobel

Run `hobel android build --help` for packaging options or `hobel doctor --android` for setup checks.
",
        Some("web") => "Build or watch-rebuild a Hobel application for WebAssembly (`wasm32-unknown-unknown`).

Usage:
  hobel web build [options]
  hobel web dev [options]

Options:
  --manifest-path <Cargo.toml>  Path to Cargo.toml (auto-detected by default)
  -p, --package <name>          Cargo package name
  --example <name>              Build an example target instead of the library/binary
  -F, --features <a,b>          Extra Cargo features (repeatable or comma-separated)
  --no-default-features         Pass --no-default-features to cargo
  --out <dir>                   Output directory for static files (default: target/web)
  --dev                         Fast unoptimized app + opt-level 1 deps (default for `hobel web dev`)
  --watch                       Rebuild on file changes and emit reload.js (default for `hobel web dev`)
  --opt                         Run `wasm-opt -Oz` on release builds
  --no-html                     Do not generate or update index.html
  --names                       Keep function names in release wasm for profiling
  -h, --help                    Show this help message
",
        Some("audit") => "Run static performance heuristics over a Hobel app's Rust sources.

Usage:
  hobel audit [--strict] [path]

Options:
  --strict    Exit with code 1 when any finding is reported
  -h, --help  Show this help message
",
        _ => "Hobel CLI — project scaffolding, pin checks, and cross-platform guarded hot reload.

Usage:
  hobel <command> [options]

Commands:
  new <path>   Create a new Hobel application with pinned dependencies and hot reload wired in
  dev          Run the app with guarded hot patching (or automatic watch-and-restart fallback)
  check        Verify Hobel git/[patch.crates-io] pins and run `cargo check`
  doctor       Check Rust toolchain, `dx` 0.7.10 status, platform libraries, and project config
  android      Build and run Android apps, list ADB devices, or read device logs
  web          Build or watch-rebuild a Hobel app for WebAssembly
  audit        Run static performance checks over a Hobel app
  help [cmd]   Show help for a command

Flags:
  -h, --help     Show help
  -V, --version  Show version and pinned Hobel revision
",
    }
}
