//! Implementations of `hobel test`, `hobel clean`, `hobel screenshot`, `hobel logs`, and `hobel install`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::CliError;
use crate::args::{CleanArgs, InstallArgs, LogsArgs, ScreenshotArgs, TestArgs};
use crate::cargo_meta::{find_manifest, load_workspace_meta, resolve_cargo};
use crate::config::{load_hobel_toml, resolve_app_identity};
use crate::dev::mirror::mirror_dir_for;
use crate::devices::find_android_tool;

/// Executes `hobel test`.
pub fn run_test(opts: &TestArgs) -> Result<(), CliError> {
    let cwd = env::current_dir()
        .map_err(|e| CliError::new(format!("cannot read current directory: {e}")))?;
    let manifest_path = find_manifest(opts.manifest_path.as_deref(), &cwd)?;
    let cargo = resolve_cargo();

    let mut cmd = Command::new(&cargo);
    cmd.arg("test").arg("--manifest-path").arg(&manifest_path);
    if let Some(pkg) = &opts.package {
        cmd.arg("-p").arg(pkg);
    }
    if opts.no_default_features {
        cmd.arg("--no-default-features");
    }
    if !opts.features.is_empty() {
        cmd.arg("--features").arg(opts.features.join(","));
    }
    if opts.release {
        cmd.arg("--release");
    } else if let Some(prof) = &opts.profile {
        cmd.arg("--profile").arg(prof);
    }
    if let Some(jobs) = opts.jobs {
        cmd.arg("-j").arg(jobs.to_string());
    }
    if let Some(td) = &opts.target_dir {
        cmd.arg("--target-dir").arg(td);
    }
    if !opts.no_strict {
        cmd.env("HOBEL_PAINT_KEEP_STRICT", "1");
    }
    if opts.headless {
        cmd.env("HOBEL_ALLOW_NO_GPU", "1");
    }
    cmd.args(&opts.cargo_args);

    let status = cmd
        .status()
        .map_err(|e| CliError::new(format!("failed to run cargo test: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(CliError::with_code(
            "cargo test failed",
            status.code().unwrap_or(1),
        ))
    }
}

/// Executes `hobel clean`.
pub fn run_clean(opts: &CleanArgs) -> Result<(), CliError> {
    let cwd = env::current_dir()
        .map_err(|e| CliError::new(format!("cannot read current directory: {e}")))?;
    let manifest_path = find_manifest(opts.manifest_path.as_deref(), &cwd)?;
    let ws = load_workspace_meta(&manifest_path)?;

    let mut cmd = Command::new(&ws.cargo_bin);
    cmd.arg("clean").arg("--manifest-path").arg(&manifest_path);
    if let Some(pkg) = &opts.package {
        cmd.arg("-p").arg(pkg);
    }
    if let Some(td) = &opts.target_dir {
        cmd.arg("--target-dir").arg(td);
    }
    let status = cmd
        .status()
        .map_err(|e| CliError::new(format!("failed to run cargo clean: {e}")))?;
    if !status.success() {
        return Err(CliError::with_code(
            "cargo clean failed",
            status.code().unwrap_or(1),
        ));
    }

    let base_target = opts.target_dir.as_ref().unwrap_or(&ws.target_dir);
    for sub in ["web", "android", "ios"] {
        let p = base_target.join(sub);
        if p.exists() {
            fs::remove_dir_all(&p).ok();
        }
    }

    let mirror = mirror_dir_for(&manifest_path);
    if mirror.exists() {
        fs::remove_dir_all(&mirror).ok();
    }
    println!("Cleaned Cargo and Hobel build artifacts.");
    Ok(())
}

/// Captures a PNG from a running app, or renders a headless PNG and/or element tree.
pub fn run_screenshot(opts: &ScreenshotArgs) -> Result<(), CliError> {
    if let Some(inspect) = &opts.live {
        return crate::inspect::run(inspect);
    }
    let cwd = env::current_dir()
        .map_err(|e| CliError::new(format!("cannot read current directory: {e}")))?;
    let manifest_path = find_manifest(opts.manifest_path.as_deref(), &cwd)?;
    let ws = load_workspace_meta(&manifest_path)?;
    let pkg = ws.select_package(opts.package.as_deref(), &manifest_path)?;

    let mut features = opts.features.clone();
    if opts.release && pkg.features.contains("tooling") && !features.iter().any(|f| f == "tooling") {
        features.push("tooling".to_string());
    }

    let mut cmd = Command::new(&ws.cargo_bin);
    cmd.arg("run")
        .arg("--manifest-path")
        .arg(&manifest_path)
        .arg("-p")
        .arg(&pkg.name);
    if let Some(bin) = &opts.bin {
        cmd.arg("--bin").arg(bin);
    } else if let Some(example) = &opts.example {
        cmd.arg("--example").arg(example);
    }
    if opts.no_default_features {
        cmd.arg("--no-default-features");
    }
    if !features.is_empty() {
        cmd.arg("--features").arg(features.join(","));
    }
    if opts.release {
        cmd.arg("--release");
    }
    cmd.arg("--");

    if let Some(out) = &opts.out {
        cmd.arg("--snap").arg(out);
    } else if !opts.tree {
        cmd.arg("--snap").arg("screenshot.png");
    }
    if opts.tree {
        cmd.arg("--tree");
    }
    if let Some(scene) = &opts.scene {
        cmd.arg("--scene").arg(scene);
    }
    if let Some((w, h)) = opts.size {
        cmd.arg("--size").arg(format!("{w}x{h}"));
    }
    if let Some(script) = &opts.script {
        cmd.arg("--script").arg(script);
    }
    cmd.args(&opts.app_args);

    let status = cmd
        .status()
        .map_err(|e| CliError::new(format!("failed to run headless screenshot: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(CliError::with_code(
            "headless screenshot run failed",
            status.code().unwrap_or(1),
        ))
    }
}

/// Executes `hobel logs [-d <device>] [-- <adb-logcat-args>...]`.
pub fn run_logs(opts: &LogsArgs) -> Result<(), CliError> {
    let mut forward = Vec::new();
    if let Some(dev) = &opts.device
        && dev != "android"
    {
        forward.push("-s".to_string());
        forward.push(dev.clone());
    }
    if !opts.extra_args.is_empty() {
        forward.push("--".to_string());
        forward.extend(opts.extra_args.iter().cloned());
    }
    let code = crate::android::invoke("logcat", forward)?;
    if code == 0 {
        Ok(())
    } else {
        Err(CliError::with_code("", code))
    }
}

/// Executes `hobel install [-d <device|macos|ios>]`, installing a previously built artifact.
pub fn run_install(opts: &InstallArgs) -> Result<(), CliError> {
    let cwd = env::current_dir()
        .map_err(|e| CliError::new(format!("cannot read current directory: {e}")))?;
    let target = opts.device.as_deref().unwrap_or_else(|| {
        if cfg!(target_os = "macos") && opts.bundle.is_some() {
            "macos"
        } else {
            "android"
        }
    });

    if target == "macos" {
        let manifest_path = find_manifest(opts.manifest_path.as_deref(), &cwd)?;
        let ws = load_workspace_meta(&manifest_path)?;
        let pkg = ws.select_package(opts.package.as_deref(), &manifest_path)?;
        let hobel_cfg = load_hobel_toml(&pkg.crate_dir, &ws.workspace_root)?
            .map(|(_, c)| c)
            .unwrap_or_default();
        let (identity, _) = resolve_app_identity(
            &hobel_cfg,
            &pkg.crate_dir,
            pkg,
            opts.flavor.as_deref(),
            None,
            None,
            &[],
        )?;

        let mut args = vec![
            "--name".to_string(),
            identity.name,
            "--id".to_string(),
            identity.id,
        ];
        if let Some(bundle) = &opts.bundle {
            args.push("--bundle".to_string());
            args.push(bundle.to_string_lossy().into_owned());
        } else {
            let profile_dir = if opts.release { "release" } else { "debug" };
            let exe = hobel_cfg
                .run
                .bin
                .clone()
                .unwrap_or_else(|| pkg.name.clone());
            let bin_path = ws.target_dir.join(profile_dir).join(&exe);
            if !bin_path.is_file() {
                return Err(CliError::new(format!(
                    "binary {} not found — run `hobel build desktop{}` first or pass --bundle <App.app>",
                    bin_path.display(),
                    if opts.release { " --release" } else { "" }
                )));
            }
            args.push("--exe".to_string());
            args.push(exe);
            args.push("--bin".to_string());
            args.push(bin_path.to_string_lossy().into_owned());
        }
        return crate::apple::run_mac_app(&args, &cwd);
    }

    if target == "ios" {
        if !cfg!(target_os = "macos") {
            return Err(CliError::new("iOS Simulator install requires a macOS host"));
        }
        let bundle = match &opts.bundle {
            Some(b) => b.clone(),
            None => find_default_ios_bundle(&cwd, opts)?,
        };
        let status = Command::new("xcrun")
            .args(["simctl", "install", "booted"])
            .arg(&bundle)
            .status()
            .map_err(|e| CliError::new(format!("failed to run xcrun simctl install: {e}")))?;
        if status.success() {
            println!("Installed {} on booted iOS Simulator.", bundle.display());
            return Ok(());
        }
        return Err(CliError::with_code(
            "xcrun simctl install failed",
            status.code().unwrap_or(1),
        ));
    }

    // Android APK install via adb
    let adb = find_android_tool("platform-tools", "adb").ok_or_else(|| {
        CliError::new("Android `adb` not found; set ANDROID_HOME or add platform-tools to PATH")
    })?;
    let apk = match &opts.apk {
        Some(a) => a.clone(),
        None => find_default_apk(&cwd, opts)?,
    };
    if !apk.is_file() {
        return Err(CliError::new(format!(
            "APK not found at {} — run `hobel build apk` first or pass --apk <file.apk>",
            apk.display()
        )));
    }
    let mut cmd = Command::new(adb);
    if target != "android" {
        cmd.args(["-s", target]);
    }
    cmd.args(["install", "-r"]).arg(&apk);
    let status = cmd
        .status()
        .map_err(|e| CliError::new(format!("failed to run adb install: {e}")))?;
    if status.success() {
        println!("Installed {}.", apk.display());
        Ok(())
    } else {
        Err(CliError::with_code(
            "adb install failed",
            status.code().unwrap_or(1),
        ))
    }
}

fn find_default_apk(cwd: &Path, opts: &InstallArgs) -> Result<PathBuf, CliError> {
    let manifest_path = find_manifest(opts.manifest_path.as_deref(), cwd)?;
    let ws = load_workspace_meta(&manifest_path)?;
    let pkg = ws.select_package(opts.package.as_deref(), &manifest_path)?;
    let root = ws.target_dir.join("android").join(&pkg.name);
    let (profile_dir, flag) = if opts.release { ("release", " --release") } else { ("", "") };
    fs::read_dir(&root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|abi| fs::read_dir(abi.path().join(profile_dir)).ok())
        .flat_map(|files| files.flatten())
        .filter(|file| file.path().extension().is_some_and(|ext| ext == "apk"))
        .max_by_key(|file| file.metadata().and_then(|meta| meta.modified()).ok())
        .map(|file| file.path())
        .ok_or_else(|| {
            CliError::new(format!(
                "no APK found under {} — run `hobel build apk{flag}` first or pass --apk <file.apk>",
                root.display()
            ))
        })
}

fn find_default_ios_bundle(cwd: &Path, opts: &InstallArgs) -> Result<PathBuf, CliError> {
    let manifest_path = find_manifest(opts.manifest_path.as_deref(), cwd)?;
    let ws = load_workspace_meta(&manifest_path)?;
    let pkg = ws.select_package(opts.package.as_deref(), &manifest_path)?;
    let prof = if opts.release { "release" } else { "debug" };
    let dir = ws.target_dir.join("ios").join(&pkg.name).join("aarch64-apple-ios-sim").join(prof);
    if let Ok(entries) = fs::read_dir(&dir) {
        for e in entries.flatten() {
            if e.path().extension().and_then(|s| s.to_str()) == Some("app") {
                return Ok(e.path());
            }
        }
    }
    Err(CliError::new(format!(
        "no .app bundle found under {} — run `hobel build ios` first or pass --bundle <App.app>",
        dir.display()
    )))
}
