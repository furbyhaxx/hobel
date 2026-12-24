//! Cross-platform `hobel run` orchestration across desktop, web, Android, and iOS.

pub mod fingerprint;
pub mod hot;
pub mod mirror;
pub mod proc;
pub mod restart;
pub mod state;
pub(crate) mod tokens;

use std::path::{Path, PathBuf};

use crate::CliError;
use crate::args::{BuildArgs, BuildTarget, DevMode, RunArgs, WebAction, WebArgs};
use crate::build_cmd::{CargoEnv, build_android_packager_args, build_ios_args};
use crate::config::{ResolvedRunConfig, RunOverrides, resolve_run_config};
use crate::dx::{self, DxStatus};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectedMode {
    Hot {
        dx_path: PathBuf,
        windows_opt_in_notice: bool,
    },
    Restart {
        reason: Option<String>,
    },
}

/// Decides whether `hobel run` on desktop runs guarded `dx` hot patching or watch-and-restart.
pub fn select_mode(
    requested: DevMode,
    is_windows: bool,
    has_hot_feature: bool,
    dx_status: &DxStatus,
) -> Result<SelectedMode, CliError> {
    match requested {
        DevMode::Restart => Ok(SelectedMode::Restart { reason: None }),
        DevMode::Hot => {
            if !has_hot_feature {
                return Err(CliError::new(
                    "live hot patching requires `hot = [\"hobel/hot\"]` under [features] in Cargo.toml (or run `hobel run --mode restart`)",
                ));
            }
            match dx_status {
                DxStatus::Ready { path, .. } => Ok(SelectedMode::Hot {
                    dx_path: path.clone(),
                    windows_opt_in_notice: is_windows,
                }),
                DxStatus::WrongVersion { path, version } => Err(CliError::new(format!(
                    "expected dioxus-cli {} for `--mode hot`, found '{}' at {} (the Deno `dx` command is unrelated). Install with: {} (or set HOBEL_DX / HOBEL_DX_UNPINNED=1 for a custom/newer dx build)",
                    crate::REQUIRED_DX_VERSION,
                    version,
                    path.display(),
                    DxStatus::install_hint()
                ))),
                DxStatus::Missing => Err(CliError::new(format!(
                    "dioxus-cli {} is required for `--mode hot`. Install with: {}",
                    crate::REQUIRED_DX_VERSION,
                    DxStatus::install_hint()
                ))),
            }
        }
        DevMode::Auto => {
            if is_windows {
                return Ok(SelectedMode::Restart {
                    reason: Some(
                        "running in watch-and-restart mode on Windows (stock upstream dx 0.7.10 has known Windows patching bugs; pass --mode hot or set mode = \"hot\" in Hobel.toml with a patched/newer dx via HOBEL_DX or HOBEL_DX_UNPINNED=1 to opt in)".to_string(),
                    ),
                });
            }
            if !has_hot_feature {
                return Ok(SelectedMode::Restart {
                    reason: Some(
                        "no `hot` feature in Cargo.toml; running in watch-and-restart mode (add `hot = [\"hobel/hot\"]` under [features] to enable live fn-body patching)".to_string(),
                    ),
                });
            }
            match dx_status {
                DxStatus::Ready { path, .. } => Ok(SelectedMode::Hot {
                    dx_path: path.clone(),
                    windows_opt_in_notice: false,
                }),
                DxStatus::WrongVersion { path, version } => Ok(SelectedMode::Restart {
                    reason: Some(format!(
                        "found '{}' at {} instead of dioxus-cli {}; running in watch-and-restart mode (install with: {}, or set HOBEL_DX / HOBEL_DX_UNPINNED=1)",
                        version,
                        path.display(),
                        crate::REQUIRED_DX_VERSION,
                        DxStatus::install_hint()
                    )),
                }),
                DxStatus::Missing => Ok(SelectedMode::Restart {
                    reason: Some(format!(
                        "dioxus-cli {} not found; running in watch-and-restart mode (for live fn-body patching: {})",
                        crate::REQUIRED_DX_VERSION,
                        DxStatus::install_hint()
                    )),
                }),
            }
        }
    }
}

fn fit_app_args(
    selected: SelectedMode,
    requested: DevMode,
    app_args: &[String],
) -> Result<SelectedMode, CliError> {
    let SelectedMode::Hot { .. } = selected else {
        return Ok(selected);
    };
    let Some(arg) = hot::dx_unsplittable_arg(app_args) else {
        return Ok(selected);
    };
    let why = format!(
        "dx {} splits app arguments on whitespace, so {arg:?} can't reach the app as given",
        crate::REQUIRED_DX_VERSION
    );
    if requested == DevMode::Hot {
        return Err(CliError::new(format!(
            "{why}; run `hobel run --mode restart` to pass it intact"
        )));
    }
    Ok(SelectedMode::Restart {
        reason: Some(format!("{why}; running in watch-and-restart mode")),
    })
}

pub fn overrides_from_run_args(args: &RunArgs) -> RunOverrides {
    RunOverrides {
        manifest_path: args.manifest_path.clone(),
        package: args.package.clone(),
        bin: args.bin.clone(),
        features: args.features.clone(),
        no_default_features: args.no_default_features,
        profile: args.profile.clone(),
        release: args.release,
        flavor: args.flavor.clone(),
        defines: args.defines.clone(),
        patch: args.patch.clone(),
        port: args.port,
        web_port: args.web_port,
        mode: args.mode,
        interactive: args.interactive,
        jobs: args.jobs,
        target_dir: args.target_dir.clone(),
        mobile: args.mobile,
        app_args: args.app_args.clone(),
    }
}

/// Resolves project config and runs `hobel run` on the selected device (`desktop`, `web`, `android`, `ios`, or serial).
pub fn run(args: &RunArgs) -> Result<(), CliError> {
    let cwd = std::env::current_dir()
        .map_err(|err| CliError::new(format!("cannot read current directory: {err}")))?;
    let overrides = overrides_from_run_args(args);
    let cfg: ResolvedRunConfig = resolve_run_config(&overrides, &cwd)?;

    let device = args.device.as_deref().unwrap_or("desktop");
    match device {
        "desktop" | "host" | "macos" | "linux" | "windows" => run_desktop(&overrides, cfg, &cwd),
        "web" | "chrome" | "browser" => run_web_target(args, &cfg),
        "ios" | "simulator" => run_ios_target(args, &cfg, &cwd),
        other => run_android_target(args, &cfg, (other != "android").then_some(other)),
    }
}

fn run_desktop(
    overrides: &RunOverrides,
    cfg: ResolvedRunConfig,
    cwd: &Path,
) -> Result<(), CliError> {
    // Release or custom non-hot profiles bypass dx hot patching and use cargo run watch-and-restart.
    let requested = if cfg.release || cfg.profile.is_some() {
        DevMode::Restart
    } else {
        cfg.mode
    };
    let dx_status = if requested == DevMode::Restart {
        DxStatus::Missing
    } else {
        dx::detect()
    };

    let selected = select_mode(
        requested,
        cfg!(windows),
        cfg.meta.has_hot_feature,
        &dx_status,
    )?;
    match fit_app_args(selected, requested, &cfg.app_args)? {
        SelectedMode::Hot {
            dx_path,
            windows_opt_in_notice,
        } => {
            if windows_opt_in_notice {
                eprintln!(
                    "hobel run: --mode hot on Windows is opt-in while stock upstream dx {} has known Windows patching bugs (set HOBEL_DX or HOBEL_DX_UNPINNED=1 to use a patched/newer dx)",
                    crate::REQUIRED_DX_VERSION
                );
            }
            hot::run_hot_with_reloader(cfg, &dx_path, || resolve_run_config(overrides, cwd))
        }
        SelectedMode::Restart { reason } => {
            if let Some(msg) = reason {
                eprintln!("hobel run: {msg}");
            }
            restart::run_restart_with_reloader(cfg, || resolve_run_config(overrides, cwd))
        }
    }
}

/// Jobs only when `-j` was given: `cfg.jobs` falls back to the two jobs of the desktop loop.
fn cargo_env(args: &RunArgs, cfg: &ResolvedRunConfig) -> CargoEnv {
    CargoEnv {
        defines: cfg.app.defines.clone(),
        target_dir: cfg.target_dir.clone(),
        jobs: args.jobs,
    }
}

fn run_web_target(args: &RunArgs, cfg: &ResolvedRunConfig) -> Result<(), CliError> {
    let cfg_base = cfg
        .config_source
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(&cfg.meta.crate_dir);
    let out = cfg.hobel_config.build.web.out.as_ref().map(|p| {
        if p.is_absolute() {
            p.clone()
        } else {
            cfg_base.join(p)
        }
    });
    let mut features = cfg.hobel_config.build.web.features.clone();
    for f in &cfg.features {
        if !features.contains(f) {
            features.push(f.clone());
        }
    }

    let web_args = WebArgs {
        action: WebAction::Dev,
        manifest_path: Some(cfg.meta.manifest_path.clone()),
        package: Some(cfg.package.clone()),
        example: args.example.clone(),
        features,
        no_default_features: cfg.no_default_features,
        out,
        opt: false,
        dev: !cfg.release,
        watch: true,
        no_html: cfg.hobel_config.build.web.html == Some(false),
        names: cfg.hobel_config.build.web.names == Some(true),
        web_port: Some(cfg.web_port),
        open: args.open,
        title: Some(cfg.app.name.clone()),
        icon: cfg.app.icon.clone(),
        cargo_env: cargo_env(args, cfg),
    };
    crate::web::run(&web_args)
}

fn run_android_target(
    args: &RunArgs,
    cfg: &ResolvedRunConfig,
    serial: Option<&str>,
) -> Result<(), CliError> {
    let cfg_base = cfg
        .config_source
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(&cfg.meta.crate_dir);
    let synthetic = BuildArgs {
        target: BuildTarget::Apk,
        manifest_path: Some(cfg.meta.manifest_path.clone()),
        package: Some(cfg.package.clone()),
        bin: cfg.bin.clone(),
        example: args.example.clone(),
        features: cfg.features.clone(),
        no_default_features: cfg.no_default_features,
        release: cfg.release,
        debug: !cfg.release,
        profile: cfg.profile.clone(),
        flavor: args.flavor.clone(),
        build_name: None,
        build_number: None,
        defines: args.defines.clone(),
        abi: None,
        out: None,
        opt: false,
        no_html: false,
        names: false,
        jobs: Some(cfg.jobs),
        target_dir: cfg.target_dir.clone(),
    };
    let mut packager_args = build_android_packager_args(
        &synthetic,
        false,
        Some(serial),
        &cfg.package,
        &cfg.meta.manifest_path,
        &cfg.hobel_config,
        cfg_base,
        &cfg.app,
        &[],
    );
    let bundle = crate::cargo_meta::bundle::Bundle::discover(
        &synthetic,
        &cfg.meta.manifest_path,
        &cfg.hobel_config,
        &[],
    )?;
    let _stage = bundle.append_args(&mut packager_args)?;
    let server = tokens::TokenServer::for_mobile(cfg)?;
    let code = crate::android::invoke_with_reload(
        "run", packager_args, &cargo_env(args, cfg), server.as_ref(),
    )?;
    if code == 0 {
        Ok(())
    } else {
        Err(CliError::with_code("", code))
    }
}

fn run_ios_target(args: &RunArgs, cfg: &ResolvedRunConfig, cwd: &Path) -> Result<(), CliError> {
    let cfg_base = cfg
        .config_source
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(&cfg.meta.crate_dir);
    let synthetic = BuildArgs {
        target: BuildTarget::Ios,
        manifest_path: Some(cfg.meta.manifest_path.clone()),
        package: Some(cfg.package.clone()),
        bin: cfg.bin.clone(),
        example: args.example.clone(),
        features: cfg.features.clone(),
        no_default_features: cfg.no_default_features,
        release: cfg.release,
        debug: !cfg.release,
        profile: cfg.profile.clone(),
        flavor: args.flavor.clone(),
        build_name: None,
        build_number: None,
        defines: args.defines.clone(),
        abi: None,
        out: None,
        opt: false,
        no_html: false,
        names: false,
        jobs: Some(cfg.jobs),
        target_dir: cfg.target_dir.clone(),
    };
    let mut ios_args = build_ios_args(
        &synthetic,
        false,
        true,
        &cfg.package,
        &cfg.meta.manifest_path,
        &cfg.hobel_config,
        cfg_base,
        &cfg.app,
        &[],
    );
    let bundle = crate::cargo_meta::bundle::Bundle::discover(
        &synthetic,
        &cfg.meta.manifest_path,
        &cfg.hobel_config,
        &[],
    )?;
    let _stage = bundle.append_args(&mut ios_args)?;
    let server = tokens::TokenServer::for_mobile(cfg)?;
    crate::apple::run_ios_session(&ios_args, cwd, &cargo_env(args, cfg), server.as_ref())
}

#[cfg(test)]
mod tests;
