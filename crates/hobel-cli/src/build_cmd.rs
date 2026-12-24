//! Multi-platform artifact builder (`hobel build <desktop|web|apk|aab|macos|ios|ipa>`).

use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::args::{BuildArgs, BuildTarget, WebAction, WebArgs};
use crate::cargo_meta::bundle::Bundle;
use crate::cargo_meta::{find_manifest, load_workspace_meta};
use crate::config::{load_hobel_toml, resolve_app_identity, HobelConfig, ResolvedAppIdentity};
use crate::CliError;

/// Applies `--define` / flavor define pairs as `HOBEL_DEFINE_<KEY>` environment variables.
pub fn apply_define_envs(cmd: &mut Command, defines: &BTreeMap<String, String>) {
    for (k, v) in defines {
        cmd.env(format!("HOBEL_DEFINE_{k}"), v);
    }
}

/// What a build hands to Cargo through the environment, which also reaches the Cargo started by
/// the Android and iOS packagers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CargoEnv {
    /// `--define` and flavor pairs.
    pub defines: BTreeMap<String, String>,
    /// `--target-dir`, absolute because Cargo starts in the app's folder.
    pub target_dir: Option<PathBuf>,
    /// `--jobs`.
    pub jobs: Option<usize>,
}

impl CargoEnv {
    /// Sets the variables on `cmd`.
    pub fn apply(&self, cmd: &mut Command) {
        apply_define_envs(cmd, &self.defines);
        if let Some(dir) = &self.target_dir {
            cmd.env("CARGO_TARGET_DIR", dir);
        }
        if let Some(jobs) = self.jobs {
            cmd.env("CARGO_BUILD_JOBS", jobs.to_string());
        }
    }
}

/// Executes `hobel build <target>`.
pub fn run(opts: &BuildArgs) -> Result<(), CliError> {
    let cwd = env::current_dir()
        .map_err(|e| CliError::new(format!("cannot read current directory: {e}")))?;
    let manifest_path = find_manifest(opts.manifest_path.as_deref(), &cwd)?;
    let ws = load_workspace_meta(&manifest_path)?;

    let prelim_dir = manifest_path.parent().unwrap_or(&cwd);
    let prelim_cfg = load_hobel_toml(prelim_dir, &ws.workspace_root)?;
    let desired_pkg = opts.package.as_deref().or_else(|| {
        prelim_cfg
            .as_ref()
            .and_then(|(_, c)| c.run.package.as_deref())
    });

    let pkg = ws.select_package(desired_pkg, &manifest_path)?;
    let loaded = load_hobel_toml(&pkg.crate_dir, &ws.workspace_root)?;
    let (cfg_path, hobel_cfg) = match loaded {
        Some((p, c)) => (Some(p), c),
        None => (None, HobelConfig::default()),
    };
    let cfg_base = cfg_path
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(&pkg.crate_dir);

    let (identity, flavor_features) = resolve_app_identity(
        &hobel_cfg,
        cfg_base,
        pkg,
        opts.flavor.as_deref(),
        opts.build_name.as_deref(),
        opts.build_number,
        &opts.defines,
    )?;

    if matches!(opts.target, BuildTarget::Web) && runs_wasm_opt(opts, &hobel_cfg) {
        crate::web::require_wasm_opt()?;
    }

    let bundle = Bundle::discover_build(opts, &pkg.manifest_path, &hobel_cfg, &flavor_features)?;
    let cargo_env = CargoEnv {
        defines: identity.defines.clone(),
        target_dir: opts.target_dir.as_ref().map(|dir| cwd.join(dir)),
        jobs: opts.jobs,
    };
    match opts.target {
        BuildTarget::Desktop => build_desktop(
            &bundle,
            opts,
            &ws,
            &pkg.name,
            &manifest_path,
            &hobel_cfg,
            &identity,
            &flavor_features,
        ),
        BuildTarget::Web => build_web(
            &bundle,
            opts,
            &pkg.name,
            &manifest_path,
            &hobel_cfg,
            cfg_base,
            &identity,
            &flavor_features,
            &cargo_env,
        ),
        BuildTarget::Apk => build_android(
            &bundle,
            opts,
            false,
            &pkg.name,
            &manifest_path,
            &hobel_cfg,
            cfg_base,
            &identity,
            &flavor_features,
            &cargo_env,
        ),
        BuildTarget::Aab => build_android(
            &bundle,
            opts,
            true,
            &pkg.name,
            &manifest_path,
            &hobel_cfg,
            cfg_base,
            &identity,
            &flavor_features,
            &cargo_env,
        ),
        BuildTarget::Macos => build_macos(
            &bundle,
            opts,
            &ws,
            &pkg.name,
            &manifest_path,
            &hobel_cfg,
            &identity,
            &flavor_features,
            &cwd,
        ),
        BuildTarget::Ios => build_ios(
            &bundle,
            opts,
            false,
            &pkg.name,
            &manifest_path,
            &hobel_cfg,
            cfg_base,
            &identity,
            &flavor_features,
            &cwd,
            &cargo_env,
        ),
        BuildTarget::Ipa => build_ios(
            &bundle,
            opts,
            true,
            &pkg.name,
            &manifest_path,
            &hobel_cfg,
            cfg_base,
            &identity,
            &flavor_features,
            &cwd,
            &cargo_env,
        ),
    }
}

fn merge_features(lists: &[&[String]]) -> Vec<String> {
    let mut out = Vec::new();
    for list in lists {
        for item in *list {
            if !out.contains(item) {
                out.push(item.clone());
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn build_desktop(
    bundle: &Bundle,
    opts: &BuildArgs,
    ws: &crate::cargo_meta::WorkspaceMeta,
    pkg_name: &str,
    manifest_path: &Path,
    hobel_cfg: &HobelConfig,
    identity: &ResolvedAppIdentity,
    flavor_features: &[String],
) -> Result<(), CliError> {
    let mut cmd = Command::new(&ws.cargo_bin);
    cmd.arg("build")
        .arg("--manifest-path")
        .arg(manifest_path)
        .arg("-p")
        .arg(pkg_name);

    let bin = opts.bin.as_ref().or(hobel_cfg.run.bin.as_ref());
    if let Some(example) = &opts.example {
        cmd.arg("--example").arg(example);
    } else if let Some(b) = bin {
        cmd.arg("--bin").arg(b);
    }

    let profile = opts.profile.as_deref().or_else(|| {
        (!opts.debug && !opts.release)
            .then_some(hobel_cfg.build.desktop.profile.as_deref())
            .flatten()
    });
    if opts.release {
        cmd.arg("--release");
    } else if let Some(prof) = profile {
        if prof == "release" {
            cmd.arg("--release");
        } else if prof != "dev" && prof != "debug" {
            cmd.arg("--profile").arg(prof);
        }
    }

    let features = merge_features(&[
        &hobel_cfg.build.desktop.features,
        flavor_features,
        &opts.features,
    ]);
    if opts.no_default_features {
        cmd.arg("--no-default-features");
    }
    if !features.is_empty() {
        cmd.arg("--features").arg(features.join(","));
    }
    if let Some(jobs) = opts.jobs {
        cmd.arg("-j").arg(jobs.to_string());
    }
    if let Some(td) = &opts.target_dir {
        cmd.arg("--target-dir").arg(td);
    }
    apply_define_envs(&mut cmd, &identity.defines);

    let status = cmd
        .status()
        .map_err(|e| CliError::new(format!("failed to run cargo build: {e}")))?;
    if status.success() {
        if opts.target == BuildTarget::Macos {
            return Ok(());
        }
        let profile_dir = if opts.release {
            "release"
        } else {
            match profile {
                None | Some("dev" | "debug") => "debug",
                Some(name) => name,
            }
        };
        let base = opts.target_dir.as_ref().unwrap_or(&ws.target_dir);
        bundle.publish(&base.join(profile_dir), pkg_name)
    } else {
        Err(CliError::with_code(
            "desktop cargo build failed",
            status.code().unwrap_or(1),
        ))
    }
}

fn runs_wasm_opt(opts: &BuildArgs, hobel_cfg: &HobelConfig) -> bool {
    let dev = opts.debug && !opts.release;
    !dev && (opts.opt || hobel_cfg.build.web.opt == Some(true))
}

#[allow(clippy::too_many_arguments)]
fn build_web(
    bundle: &Bundle,
    opts: &BuildArgs,
    pkg_name: &str,
    manifest_path: &Path,
    hobel_cfg: &HobelConfig,
    cfg_base: &Path,
    identity: &ResolvedAppIdentity,
    flavor_features: &[String],
    cargo_env: &CargoEnv,
) -> Result<(), CliError> {
    let features = merge_features(&[
        &hobel_cfg.build.web.features,
        flavor_features,
        &opts.features,
    ]);
    let dev = opts.debug && !opts.release;
    let opt = runs_wasm_opt(opts, hobel_cfg);
    let out = opts.out.clone().or_else(|| {
        hobel_cfg.build.web.out.as_ref().map(|p| {
            if p.is_absolute() {
                p.clone()
            } else {
                cfg_base.join(p)
            }
        })
    });
    let no_html = opts.no_html || hobel_cfg.build.web.html == Some(false);
    let names = opts.names || hobel_cfg.build.web.names == Some(true);

    let web_args = WebArgs {
        action: WebAction::Build,
        manifest_path: Some(manifest_path.to_path_buf()),
        package: Some(pkg_name.to_string()),
        example: opts.example.clone(),
        features,
        no_default_features: opts.no_default_features,
        out,
        opt,
        dev,
        watch: false,
        no_html,
        names,
        web_port: None,
        open: false,
        title: Some(identity.name.clone()),
        icon: identity.icon.clone(),
        cargo_env: cargo_env.clone(),
    };
    crate::web::run(&web_args)?;
    bundle.publish(
        web_args.out.as_deref().unwrap_or(Path::new("target/web")),
        pkg_name,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_android_packager_args(
    opts: &BuildArgs,
    want_aab: bool,
    install_and_launch: Option<Option<&str>>,
    pkg_name: &str,
    manifest_path: &Path,
    hobel_cfg: &HobelConfig,
    cfg_base: &Path,
    identity: &ResolvedAppIdentity,
    flavor_features: &[String],
) -> Vec<String> {
    let mut args = vec![
        "--manifest-path".to_string(),
        manifest_path.to_string_lossy().into_owned(),
        "-p".to_string(),
        pkg_name.to_string(),
        "--app-id".to_string(),
        identity.id.clone(),
        "--name".to_string(),
        identity.name.clone(),
        "--version-name".to_string(),
        identity.version.clone(),
        "--version-code".to_string(),
        identity.build_number.to_string(),
    ];

    if opts.release {
        args.push("--release".to_string());
    }

    if let Some(abi) = &opts.abi {
        args.push("--abi".to_string());
        args.push(abi.clone());
    } else if hobel_cfg.build.android.abis.len() > 1 {
        args.push("--abi".to_string());
        args.push("all".to_string());
    } else if let Some(single) = hobel_cfg.build.android.abis.first() {
        args.push("--abi".to_string());
        args.push(single.clone());
    }

    if let Some(icon) = &identity.icon {
        args.push("--icon".to_string());
        args.push(icon.to_string_lossy().into_owned());
    }
    if let Some(scheme) = identity.schemes.first() {
        args.push("--scheme".to_string());
        args.push(scheme.clone());
    }

    let cap = &identity.capabilities;
    if cap.location {
        args.push("--location".to_string());
    }
    if cap.connectivity {
        args.push("--connectivity".to_string());
    }
    if cap.biometrics {
        args.push("--biometrics".to_string());
    }
    if cap.microphone {
        args.push("--permission".to_string());
        args.push("android.permission.RECORD_AUDIO".to_string());
    }
    if cap.media_playback {
        args.push("--media-playback".to_string());
    }
    if cap.background_jobs {
        args.push("--background-jobs".to_string());
    }
    for (enabled, flag) in [
        (cap.alarms, "--alarms"),
        (cap.exact_alarms, "--exact-alarms"),
        (cap.alarm_clock, "--alarm-clock"),
        (cap.full_screen_alarms, "--full-screen-alarms"),
    ] {
        if enabled {
            args.push(flag.to_string());
        }
    }
    for shortcut in &hobel_cfg.build.android.shortcuts {
        args.push("--app-shortcut".to_string());
        args.push(
            serde_json::json!({
                "id": shortcut.id, "label": shortcut.label,
                "icon": shortcut.icon, "url": shortcut.url,
            })
            .to_string(),
        );
    }
    for widget in &hobel_cfg.build.android.widgets {
        args.push("--home-widget".to_string());
        args.push(
            serde_json::json!({
                "id": widget.id, "label": widget.label,
                "empty": widget.empty, "url": widget.url,
            })
            .to_string(),
        );
    }
    for mime in &cap.share_targets {
        args.push("--share-target".to_string());
        args.push(mime.clone());
    }
    for perm in &cap.android_permissions {
        args.push("--permission".to_string());
        args.push(perm.clone());
    }

    if let Some(custom_manifest) = &hobel_cfg.build.android.manifest {
        let p = resolve_rel(cfg_base, custom_manifest);
        if p.is_file() {
            args.push("--android-manifest".to_string());
            args.push(p.to_string_lossy().into_owned());
        }
    }
    for ksrc in &hobel_cfg.build.android.kotlin_src {
        args.push("--kotlin-src".to_string());
        args.push(resolve_rel(cfg_base, ksrc).to_string_lossy().into_owned());
    }
    if let Some(ks) = &hobel_cfg.build.android.keystore {
        args.push("--ks".to_string());
        args.push(resolve_rel(cfg_base, ks).to_string_lossy().into_owned());
    }
    if let Some(alias) = &hobel_cfg.build.android.key_alias {
        args.push("--ks-alias".to_string());
        args.push(alias.clone());
    }
    if want_aab {
        args.push("--aab".to_string());
    }
    if let Some(out) = &opts.out {
        args.push("--out".to_string());
        args.push(out.to_string_lossy().into_owned());
    }

    let features = merge_features(&[
        &hobel_cfg.build.android.features,
        flavor_features,
        &opts.features,
    ]);
    if opts.no_default_features {
        args.push("--no-default-features".to_string());
    }
    for f in &features {
        args.push("-F".to_string());
        args.push(f.clone());
    }

    if let Some(serial_opt) = install_and_launch {
        args.push("--install".to_string());
        args.push("--launch".to_string());
        args.push("--logcat".to_string());
        if let Some(serial) = serial_opt {
            args.push("-s".to_string());
            args.push(serial.to_string());
        }
    }

    args
}

#[allow(clippy::too_many_arguments)]
fn build_android(
    bundle: &Bundle,
    opts: &BuildArgs,
    want_aab: bool,
    pkg_name: &str,
    manifest_path: &Path,
    hobel_cfg: &HobelConfig,
    cfg_base: &Path,
    identity: &ResolvedAppIdentity,
    flavor_features: &[String],
    cargo_env: &CargoEnv,
) -> Result<(), CliError> {
    let mut args = build_android_packager_args(
        opts,
        want_aab,
        None,
        pkg_name,
        manifest_path,
        hobel_cfg,
        cfg_base,
        identity,
        flavor_features,
    );
    let _stage = bundle.append_args(&mut args)?;
    let code = crate::android::invoke_with_env("build", args, cargo_env)?;
    if code == 0 {
        Ok(())
    } else {
        Err(CliError::with_code("", code))
    }
}

#[allow(clippy::too_many_arguments)]
fn build_macos(
    bundle: &Bundle,
    opts: &BuildArgs,
    ws: &crate::cargo_meta::WorkspaceMeta,
    pkg_name: &str,
    manifest_path: &Path,
    hobel_cfg: &HobelConfig,
    identity: &ResolvedAppIdentity,
    flavor_features: &[String],
    cwd: &Path,
) -> Result<(), CliError> {
    if !cfg!(target_os = "macos") {
        return Err(CliError::new("`hobel build macos` requires a macOS host"));
    }
    let mut desktop_opts = opts.clone();
    if !desktop_opts.debug {
        desktop_opts.release = true;
    }
    let mac_features = merge_features(&[
        &hobel_cfg.build.macos.features,
        flavor_features,
        &opts.features,
    ]);
    desktop_opts.features = mac_features;
    build_desktop(
        bundle,
        &desktop_opts,
        ws,
        pkg_name,
        manifest_path,
        hobel_cfg,
        identity,
        &[],
    )?;

    let exe = opts
        .bin
        .clone()
        .or_else(|| hobel_cfg.run.bin.clone())
        .unwrap_or_else(|| pkg_name.to_string());
    let prof_dir = if desktop_opts.release {
        "release"
    } else {
        "debug"
    };
    let base_td = opts.target_dir.as_ref().unwrap_or(&ws.target_dir);
    let bin_path = base_td.join(prof_dir).join(&exe);

    let mut mac_args = vec![
        "--name".to_string(),
        identity.name.clone(),
        "--id".to_string(),
        identity.id.clone(),
        "--exe".to_string(),
        exe,
        "--bin".to_string(),
        bin_path.to_string_lossy().into_owned(),
    ];
    if let Some(icon) = &identity.icon {
        mac_args.push("--icon".to_string());
        mac_args.push(icon.to_string_lossy().into_owned());
    }
    if let Some(scheme) = identity.schemes.first() {
        mac_args.push("--scheme".to_string());
        mac_args.push(scheme.clone());
    }
    if identity.capabilities.microphone {
        mac_args.push("--mic".to_string());
        mac_args.push(format!(
            "{} uses the microphone when requested.",
            identity.name
        ));
    }
    let _stage = bundle.append_args(&mut mac_args)?;
    crate::apple::run_mac_app(&mac_args, cwd)
}

#[allow(clippy::too_many_arguments)]
pub fn build_ios_args(
    opts: &BuildArgs,
    want_ipa: bool,
    install_sim: bool,
    pkg_name: &str,
    manifest_path: &Path,
    hobel_cfg: &HobelConfig,
    cfg_base: &Path,
    identity: &ResolvedAppIdentity,
    flavor_features: &[String],
) -> Vec<String> {
    let mut args = vec![
        "--manifest-path".to_string(),
        manifest_path.to_string_lossy().into_owned(),
        "-p".to_string(),
        pkg_name.to_string(),
        "--display-name".to_string(),
        identity.name.clone(),
        "--bundle-id".to_string(),
        identity.id.clone(),
        "--version".to_string(),
        identity.version.clone(),
        "--build-number".to_string(),
        identity.build_number.to_string(),
    ];
    if let Some(bin) = opts.bin.as_ref().or(hobel_cfg.run.bin.as_ref()) {
        args.push("--bin".to_string());
        args.push(bin.clone());
    }
    if let Some(dt) = &hobel_cfg.build.ios.deployment_target {
        args.push("--deployment-target".to_string());
        args.push(dt.clone());
    }
    if want_ipa {
        args.push("--target".to_string());
        args.push("device".to_string());
        args.push("--ipa".to_string());
    }
    if opts.release || want_ipa {
        args.push("--release".to_string());
    }
    if let Some(icon) = &identity.icon {
        args.push("--icon".to_string());
        args.push(icon.to_string_lossy().into_owned());
    }
    if let Some(sign) = &hobel_cfg.build.ios.sign {
        args.push("--sign".to_string());
        args.push(sign.clone());
    }
    if let Some(pp) = &hobel_cfg.build.ios.provisioning_profile {
        args.push("--provisioning-profile".to_string());
        args.push(resolve_rel(cfg_base, pp).to_string_lossy().into_owned());
    }
    if let Some(ent) = &hobel_cfg.build.ios.entitlements {
        args.push("--entitlements".to_string());
        args.push(resolve_rel(cfg_base, ent).to_string_lossy().into_owned());
    }
    if let Some(out) = &opts.out {
        args.push("--out".to_string());
        args.push(out.to_string_lossy().into_owned());
    }
    let features = merge_features(&[
        &hobel_cfg.build.ios.features,
        flavor_features,
        &opts.features,
    ]);
    if opts.no_default_features {
        args.push("--no-default-features".to_string());
    }
    if !features.is_empty() {
        args.push("--features".to_string());
        args.push(features.join(","));
    }
    if install_sim {
        args.push("--install".to_string());
    }
    args
}

#[allow(clippy::too_many_arguments)]
fn build_ios(
    bundle: &Bundle,
    opts: &BuildArgs,
    want_ipa: bool,
    pkg_name: &str,
    manifest_path: &Path,
    hobel_cfg: &HobelConfig,
    cfg_base: &Path,
    identity: &ResolvedAppIdentity,
    flavor_features: &[String],
    cwd: &Path,
    cargo_env: &CargoEnv,
) -> Result<(), CliError> {
    let mut args = build_ios_args(
        opts,
        want_ipa,
        false,
        pkg_name,
        manifest_path,
        hobel_cfg,
        cfg_base,
        identity,
        flavor_features,
    );
    let _stage = bundle.append_args(&mut args)?;
    crate::apple::run_ios_app(&args, cwd, cargo_env)
}

fn resolve_rel(base: &Path, p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base.join(p)
    }
}
