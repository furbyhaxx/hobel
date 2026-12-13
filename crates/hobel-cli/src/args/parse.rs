//! Per-command flag parsers for `hobel` and `cargo hobel`.

use std::path::PathBuf;

use crate::CliError;
use super::{
    AuditArgs, BuildArgs, BuildTarget, CheckArgs, CleanArgs, Command, CreateArgs, DevMode,
    DoctorArgs, EmulatorsArgs, InstallArgs, LogsArgs, MobilePreview, Platform, RunArgs,
    ScreenshotArgs, ShellKind, TestArgs,
};

fn next_value<'a>(args: &'a [String], i: &mut usize, flag: &str) -> Result<&'a str, CliError> {
    *i += 1;
    args.get(*i)
        .map(String::as_str)
        .ok_or_else(|| CliError::usage(format!("{flag} requires a value")))
}

fn split_flag(arg: &str) -> (&str, Option<&str>) {
    match arg.split_once('=') {
        Some((k, v)) if k.starts_with("--") || (k.starts_with('-') && k.len() == 2) => {
            (k, Some(v))
        }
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

fn parse_bool_flag(flag: &str, value: &str) -> Result<bool, CliError> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(CliError::usage(format!(
            "invalid {flag} '{other}'; expected true or false"
        ))),
    }
}

fn parse_define(raw: &str) -> Result<(String, String), CliError> {
    let Some((k, v)) = raw.split_once('=') else {
        return Err(CliError::usage(format!(
            "invalid --define '{raw}'; expected KEY=VALUE"
        )));
    };
    let key = k.trim();
    if key.is_empty()
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(CliError::usage(format!(
            "invalid --define key '{key}'; only ASCII letters, digits, and '_' are allowed"
        )));
    }
    Ok((key.to_string(), v.to_string()))
}

fn parse_port(flag: &str, v: &str) -> Result<u16, CliError> {
    let port = v
        .parse::<u16>()
        .map_err(|_| CliError::usage(format!("invalid {flag} '{v}': expected 1..=65535")))?;
    if port == 0 {
        return Err(CliError::usage(format!(
            "invalid {flag} '0': expected 1..=65535"
        )));
    }
    Ok(port)
}

fn parse_jobs(v: &str) -> Result<usize, CliError> {
    let jobs = v
        .parse::<usize>()
        .map_err(|_| CliError::usage(format!("invalid --jobs '{v}': expected positive integer")))?;
    if jobs == 0 {
        return Err(CliError::usage("invalid --jobs '0': expected positive integer"));
    }
    Ok(jobs)
}

pub(super) fn parse_create(args: &[String]) -> Result<Command, CliError> {
    let mut target: Option<PathBuf> = None;
    let mut name = None;
    let mut app_id = None;
    let mut rev = None;
    let mut git = None;
    let mut hobel_path = None;
    let mut platforms: Vec<Platform> = Vec::new();
    let mut force = false;
    let mut no_git = false;
    let mut no_lockfile = false;
    let mut with_skill = false;

    let mut i = 0;
    while i < args.len() {
        let (flag, inline) = split_flag(&args[i]);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("create".to_string()))),
            "--name" => name = Some(value_or_next(args, &mut i, "--name", inline)?.to_string()),
            "--app-id" | "--org" => {
                app_id = Some(value_or_next(args, &mut i, flag, inline)?.to_string());
            }
            "--rev" => rev = Some(value_or_next(args, &mut i, "--rev", inline)?.to_string()),
            "--git" => git = Some(value_or_next(args, &mut i, "--git", inline)?.to_string()),
            "--path" => {
                hobel_path = Some(PathBuf::from(value_or_next(args, &mut i, "--path", inline)?));
            }
            "--platforms" => {
                let v = value_or_next(args, &mut i, "--platforms", inline)?;
                for item in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    let p = Platform::parse(item)?;
                    if !platforms.contains(&p) {
                        platforms.push(p);
                    }
                }
            }
            "--force" => force = true,
            "--no-git" => no_git = true,
            "--no-lockfile" => no_lockfile = true,
            "--with-skill" | "--with-skills" => with_skill = true,
            other if other.starts_with('-') => {
                return Err(CliError::usage(format!(
                    "unknown flag for `hobel create`: {other}"
                )));
            }
            positional => {
                if target.is_some() {
                    return Err(CliError::usage(format!(
                        "unexpected extra argument for `hobel create`: {positional}"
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
            "`hobel create` requires a project path or name (for example: `hobel create my-app`)",
        ));
    };
    if platforms.is_empty() {
        platforms.push(Platform::Desktop);
    }

    Ok(Command::Create(CreateArgs {
        target,
        name,
        app_id,
        rev,
        git,
        hobel_path,
        platforms,
        force,
        no_git,
        no_lockfile,
        with_skill,
    }))
}

pub(super) fn parse_run(args: &[String]) -> Result<Command, CliError> {
    let mut opts = RunArgs {
        device: None,
        manifest_path: None,
        package: None,
        bin: None,
        example: None,
        features: Vec::new(),
        no_default_features: false,
        release: false,
        debug: false,
        profile: None,
        flavor: None,
        defines: Vec::new(),
        patch: Vec::new(),
        port: None,
        web_port: None,
        open: false,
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
            "-h" | "--help" => return Ok(Command::Help(Some("run".to_string()))),
            "-d" | "--device" => {
                let v = value_or_next(args, &mut i, flag, inline)?;
                opts.device = Some(v.to_string());
            }
            "--manifest-path" => {
                let v = value_or_next(args, &mut i, "--manifest-path", inline)?;
                opts.manifest_path = Some(PathBuf::from(v));
            }
            "-p" | "--package" => {
                opts.package = Some(value_or_next(args, &mut i, flag, inline)?.to_string());
            }
            "--bin" => {
                opts.bin = Some(value_or_next(args, &mut i, "--bin", inline)?.to_string());
            }
            "--example" => {
                opts.example = Some(value_or_next(args, &mut i, "--example", inline)?.to_string());
            }
            "-F" | "--features" => {
                let v = value_or_next(args, &mut i, flag, inline)?;
                for feat in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    opts.features.push(feat.to_string());
                }
            }
            "--no-default-features" => opts.no_default_features = true,
            "--release" => opts.release = true,
            "--debug" => opts.debug = true,
            "--perf" => opts.profile = Some("perf".to_string()),
            "--profile" => {
                opts.profile = Some(value_or_next(args, &mut i, "--profile", inline)?.to_string());
            }
            "--flavor" => {
                opts.flavor = Some(value_or_next(args, &mut i, "--flavor", inline)?.to_string());
            }
            "--define" => {
                let v = value_or_next(args, &mut i, "--define", inline)?;
                opts.defines.push(parse_define(v)?);
            }
            "--patch" => {
                opts.patch
                    .push(value_or_next(args, &mut i, "--patch", inline)?.to_string());
            }
            "--port" => {
                let v = value_or_next(args, &mut i, "--port", inline)?;
                opts.port = Some(parse_port("--port", v)?);
            }
            "--web-port" => {
                let v = value_or_next(args, &mut i, "--web-port", inline)?;
                opts.web_port = Some(parse_port("--web-port", v)?);
            }
            "--open" => opts.open = true,
            "--hot" => opts.mode = Some(DevMode::Hot),
            "--restart" => opts.mode = Some(DevMode::Restart),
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
                let v = value_or_next(args, &mut i, flag, inline)?;
                opts.jobs = Some(parse_jobs(v)?);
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
                    "unknown argument for `hobel run`: {other} (pass app arguments after `--`)"
                )));
            }
        }
        i += 1;
    }

    Ok(Command::Run(opts))
}

pub(super) fn parse_build(args: &[String]) -> Result<Command, CliError> {
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(Command::Help(Some("build".to_string())));
    };
    if matches!(first, "-h" | "--help") {
        return Ok(Command::Help(Some("build".to_string())));
    }
    let target = BuildTarget::parse(first)?;

    let mut opts = BuildArgs {
        target,
        manifest_path: None,
        package: None,
        bin: None,
        example: None,
        features: Vec::new(),
        no_default_features: false,
        release: !matches!(target, BuildTarget::Desktop),
        debug: false,
        profile: None,
        flavor: None,
        build_name: None,
        build_number: None,
        defines: Vec::new(),
        abi: None,
        out: None,
        opt: false,
        no_html: false,
        names: false,
        jobs: None,
        target_dir: None,
    };

    let rest = &args[1..];
    let mut i = 0;
    while i < rest.len() {
        let (flag, inline) = split_flag(&rest[i]);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("build".to_string()))),
            "--manifest-path" => {
                opts.manifest_path = Some(PathBuf::from(value_or_next(
                    rest,
                    &mut i,
                    "--manifest-path",
                    inline,
                )?));
            }
            "-p" | "--package" => {
                opts.package = Some(value_or_next(rest, &mut i, flag, inline)?.to_string());
            }
            "--bin" => {
                opts.bin = Some(value_or_next(rest, &mut i, "--bin", inline)?.to_string());
            }
            "--example" => {
                opts.example = Some(value_or_next(rest, &mut i, "--example", inline)?.to_string());
            }
            "-F" | "--features" => {
                let v = value_or_next(rest, &mut i, flag, inline)?;
                for feat in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    opts.features.push(feat.to_string());
                }
            }
            "--no-default-features" => opts.no_default_features = true,
            "--release" => {
                opts.release = true;
                opts.debug = false;
            }
            "--debug" => {
                opts.debug = true;
                opts.release = false;
            }
            "--perf" => {
                opts.profile = Some("perf".to_string());
                opts.release = false;
            }
            "--profile" => {
                opts.profile = Some(value_or_next(rest, &mut i, "--profile", inline)?.to_string());
                opts.release = false;
            }
            "--flavor" => {
                opts.flavor = Some(value_or_next(rest, &mut i, "--flavor", inline)?.to_string());
            }
            "--build-name" => {
                opts.build_name =
                    Some(value_or_next(rest, &mut i, "--build-name", inline)?.to_string());
            }
            "--build-number" => {
                let v = value_or_next(rest, &mut i, "--build-number", inline)?;
                let n = v.parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(|| {
                    CliError::usage(format!(
                        "invalid --build-number '{v}': expected positive integer"
                    ))
                })?;
                opts.build_number = Some(n);
            }
            "--define" => {
                let v = value_or_next(rest, &mut i, "--define", inline)?;
                opts.defines.push(parse_define(v)?);
            }
            "--abi" => {
                opts.abi = Some(value_or_next(rest, &mut i, "--abi", inline)?.to_string());
            }
            "--out" => {
                opts.out = Some(PathBuf::from(value_or_next(rest, &mut i, "--out", inline)?));
            }
            "--opt" => opts.opt = true,
            "--no-html" => opts.no_html = true,
            "--names" => opts.names = true,
            "-j" | "--jobs" => {
                let v = value_or_next(rest, &mut i, flag, inline)?;
                opts.jobs = Some(parse_jobs(v)?);
            }
            "--target-dir" => {
                opts.target_dir =
                    Some(PathBuf::from(value_or_next(rest, &mut i, "--target-dir", inline)?));
            }
            other => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel build`: {other}"
                )));
            }
        }
        i += 1;
    }

    Ok(Command::Build(opts))
}

pub(super) fn parse_install(args: &[String]) -> Result<Command, CliError> {
    let mut opts = InstallArgs {
        device: None,
        manifest_path: None,
        package: None,
        flavor: None,
        apk: None,
        bundle: None,
        release: false,
    };
    let mut i = 0;
    while i < args.len() {
        let (flag, inline) = split_flag(&args[i]);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("install".to_string()))),
            "-d" | "--device" => {
                opts.device = Some(value_or_next(args, &mut i, flag, inline)?.to_string());
            }
            "--manifest-path" => {
                opts.manifest_path = Some(PathBuf::from(value_or_next(
                    args,
                    &mut i,
                    "--manifest-path",
                    inline,
                )?));
            }
            "-p" | "--package" => {
                opts.package = Some(value_or_next(args, &mut i, flag, inline)?.to_string());
            }
            "--flavor" => {
                opts.flavor = Some(value_or_next(args, &mut i, "--flavor", inline)?.to_string());
            }
            "--apk" => {
                opts.apk = Some(PathBuf::from(value_or_next(args, &mut i, "--apk", inline)?));
            }
            "--bundle" => {
                opts.bundle =
                    Some(PathBuf::from(value_or_next(args, &mut i, "--bundle", inline)?));
            }
            "--release" => opts.release = true,
            other => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel install`: {other}"
                )));
            }
        }
        i += 1;
    }
    Ok(Command::Install(opts))
}

pub(super) fn parse_devices(args: &[String]) -> Result<Command, CliError> {
    if let Some(a) = args.first() {
        return match a.as_str() {
            "-h" | "--help" => Ok(Command::Help(Some("devices".to_string()))),
            other => Err(CliError::usage(format!(
                "unknown argument for `hobel devices`: {other}"
            ))),
        };
    }
    Ok(Command::Devices)
}

pub(super) fn parse_emulators(args: &[String]) -> Result<Command, CliError> {
    let mut launch = None;
    let mut i = 0;
    while i < args.len() {
        let (flag, inline) = split_flag(&args[i]);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("emulators".to_string()))),
            "--launch" => {
                launch = Some(value_or_next(args, &mut i, "--launch", inline)?.to_string());
            }
            other => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel emulators`: {other}"
                )));
            }
        }
        i += 1;
    }
    Ok(Command::Emulators(EmulatorsArgs { launch }))
}

pub(super) fn parse_logs(args: &[String]) -> Result<Command, CliError> {
    let mut device = None;
    let mut extra_args = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let raw = args[i].as_str();
        if raw == "--" {
            extra_args.extend(args[i + 1..].iter().cloned());
            break;
        }
        let (flag, inline) = split_flag(raw);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("logs".to_string()))),
            "-d" | "--device" | "-s" | "--serial" => {
                device = Some(value_or_next(args, &mut i, flag, inline)?.to_string());
            }
            other => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel logs`: {other} (pass adb logcat flags after `--`)"
                )));
            }
        }
        i += 1;
    }
    Ok(Command::Logs(LogsArgs { device, extra_args }))
}

pub(super) fn parse_test(args: &[String]) -> Result<Command, CliError> {
    let mut opts = TestArgs {
        manifest_path: None,
        package: None,
        features: Vec::new(),
        no_default_features: false,
        release: false,
        profile: None,
        headless: false,
        no_strict: false,
        jobs: None,
        target_dir: None,
        cargo_args: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let raw = args[i].as_str();
        if raw == "--" {
            opts.cargo_args.push("--".to_string());
            opts.cargo_args.extend(args[i + 1..].iter().cloned());
            break;
        }
        let (flag, inline) = split_flag(raw);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("test".to_string()))),
            "--manifest-path" => {
                opts.manifest_path = Some(PathBuf::from(value_or_next(
                    args,
                    &mut i,
                    "--manifest-path",
                    inline,
                )?));
            }
            "-p" | "--package" => {
                opts.package = Some(value_or_next(args, &mut i, flag, inline)?.to_string());
            }
            "-F" | "--features" => {
                let v = value_or_next(args, &mut i, flag, inline)?;
                for feat in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    opts.features.push(feat.to_string());
                }
            }
            "--no-default-features" => opts.no_default_features = true,
            "--release" => opts.release = true,
            "--profile" => {
                opts.profile = Some(value_or_next(args, &mut i, "--profile", inline)?.to_string());
            }
            "--headless" => opts.headless = true,
            "--no-strict" => opts.no_strict = true,
            "-j" | "--jobs" => {
                let v = value_or_next(args, &mut i, flag, inline)?;
                opts.jobs = Some(parse_jobs(v)?);
            }
            "--target-dir" => {
                opts.target_dir =
                    Some(PathBuf::from(value_or_next(args, &mut i, "--target-dir", inline)?));
            }
            other => opts.cargo_args.push(other.to_string()),
        }
        i += 1;
    }
    Ok(Command::Test(opts))
}

pub(super) fn parse_check(args: &[String]) -> Result<Command, CliError> {
    let mut opts = CheckArgs {
        manifest_path: None,
        lock_path: None,
        hobel_manifest: None,
        wasm_bindgen_cli: None,
        pins_only: false,
        audit: false,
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
                opts.manifest_path = Some(PathBuf::from(value_or_next(
                    args,
                    &mut i,
                    "--manifest-path",
                    inline,
                )?));
            }
            "--lock" => {
                opts.lock_path =
                    Some(PathBuf::from(value_or_next(args, &mut i, "--lock", inline)?));
            }
            "--hobel-manifest" => {
                opts.hobel_manifest = Some(PathBuf::from(value_or_next(
                    args,
                    &mut i,
                    "--hobel-manifest",
                    inline,
                )?));
            }
            "--wasm-bindgen-cli" => {
                opts.wasm_bindgen_cli = Some(
                    value_or_next(args, &mut i, "--wasm-bindgen-cli", inline)?.to_string(),
                );
            }
            "--pins-only" => opts.pins_only = true,
            "--audit" => opts.audit = true,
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

pub(super) fn parse_doctor(args: &[String]) -> Result<Command, CliError> {
    let mut opts = DoctorArgs {
        manifest_path: None,
        hobel_manifest: None,
        android: false,
        web: false,
        ios: false,
    };
    let mut i = 0;
    while i < args.len() {
        let (flag, inline) = split_flag(&args[i]);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("doctor".to_string()))),
            "--manifest-path" => {
                opts.manifest_path = Some(PathBuf::from(value_or_next(
                    args,
                    &mut i,
                    "--manifest-path",
                    inline,
                )?));
            }
            "--hobel-manifest" => {
                opts.hobel_manifest = Some(PathBuf::from(value_or_next(
                    args,
                    &mut i,
                    "--hobel-manifest",
                    inline,
                )?));
            }
            "--android" => opts.android = true,
            "--web" => opts.web = true,
            "--ios" => opts.ios = true,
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

pub(super) fn parse_audit(args: &[String]) -> Result<Command, CliError> {
    let mut path: Option<PathBuf> = None;
    let mut strict = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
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

pub(super) fn parse_clean(args: &[String]) -> Result<Command, CliError> {
    let mut opts = CleanArgs {
        manifest_path: None,
        package: None,
        target_dir: None,
    };
    let mut i = 0;
    while i < args.len() {
        let (flag, inline) = split_flag(&args[i]);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("clean".to_string()))),
            "--manifest-path" => {
                opts.manifest_path = Some(PathBuf::from(value_or_next(
                    args,
                    &mut i,
                    "--manifest-path",
                    inline,
                )?));
            }
            "-p" | "--package" => {
                opts.package = Some(value_or_next(args, &mut i, flag, inline)?.to_string());
            }
            "--target-dir" => {
                opts.target_dir =
                    Some(PathBuf::from(value_or_next(args, &mut i, "--target-dir", inline)?));
            }
            other => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel clean`: {other}"
                )));
            }
        }
        i += 1;
    }
    Ok(Command::Clean(opts))
}

pub(super) fn parse_screenshot(args: &[String]) -> Result<Command, CliError> {
    let mut opts = ScreenshotArgs {
        manifest_path: None,
        package: None,
        bin: None,
        example: None,
        features: Vec::new(),
        no_default_features: false,
        release: false,
        out: None,
        scene: None,
        size: None,
        tree: false,
        script: None,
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
            "-h" | "--help" => return Ok(Command::Help(Some("screenshot".to_string()))),
            "--manifest-path" => {
                opts.manifest_path = Some(PathBuf::from(value_or_next(
                    args,
                    &mut i,
                    "--manifest-path",
                    inline,
                )?));
            }
            "-p" | "--package" => {
                opts.package = Some(value_or_next(args, &mut i, flag, inline)?.to_string());
            }
            "--bin" => {
                opts.bin = Some(value_or_next(args, &mut i, "--bin", inline)?.to_string());
            }
            "--example" => {
                opts.example = Some(value_or_next(args, &mut i, "--example", inline)?.to_string());
            }
            "-F" | "--features" => {
                let v = value_or_next(args, &mut i, flag, inline)?;
                for feat in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    opts.features.push(feat.to_string());
                }
            }
            "--no-default-features" => opts.no_default_features = true,
            "--release" => opts.release = true,
            "-o" | "--out" => {
                opts.out = Some(PathBuf::from(value_or_next(args, &mut i, flag, inline)?));
            }
            "--scene" => {
                opts.scene = Some(value_or_next(args, &mut i, "--scene", inline)?.to_string());
            }
            "--size" => {
                let v = value_or_next(args, &mut i, "--size", inline)?;
                let Some((ws, hs)) = v.split_once('x').or_else(|| v.split_once('X')) else {
                    return Err(CliError::usage(format!(
                        "invalid --size '{v}'; expected WxH (e.g. 1280x800)"
                    )));
                };
                let w = ws.parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(|| {
                    CliError::usage(format!("invalid width in --size '{v}'"))
                })?;
                let h = hs.parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(|| {
                    CliError::usage(format!("invalid height in --size '{v}'"))
                })?;
                opts.size = Some((w, h));
            }
            "--tree" => opts.tree = true,
            "--script" => {
                opts.script = Some(PathBuf::from(value_or_next(args, &mut i, "--script", inline)?));
            }
            other => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel screenshot`: {other}"
                )));
            }
        }
        i += 1;
    }
    Ok(Command::Screenshot(opts))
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

