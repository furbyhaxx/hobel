//! Cross-platform watch-and-restart loop using `cargo run`.

use std::process::Command;
use std::thread;
use std::time::Duration;

use crate::CliError;
use crate::build_cmd::apply_define_envs;
use crate::config::ResolvedRunConfig;
use crate::dev::mirror::discover_layout;
use crate::dev::proc::ChildGuard;
use crate::dev::state::DevStateHandoff;
use crate::dev::tokens::TokenServer;
use crate::watch::{FileCache, diff_snapshots, scan_sources};

const POLL_INTERVAL: Duration = Duration::from_millis(150);

/// Builds the `cargo run` argument list for watch-and-restart mode.
pub fn build_cargo_run_args(cfg: &ResolvedRunConfig) -> Vec<String> {
    let mut args = vec![
        "run".to_string(),
        "--manifest-path".to_string(),
        cfg.meta.manifest_path.to_string_lossy().to_string(),
        "--package".to_string(),
        cfg.package.clone(),
    ];
    if let Some(bin) = &cfg.bin {
        args.push("--bin".to_string());
        args.push(bin.clone());
    }
    if cfg.no_default_features {
        args.push("--no-default-features".to_string());
    }
    if !cfg.features.is_empty() {
        args.push("--features".to_string());
        args.push(cfg.features.join(","));
    }
    if cfg.release {
        args.push("--release".to_string());
    } else if let Some(prof) = &cfg.profile {
        args.push("--profile".to_string());
        args.push(prof.clone());
    }
    if !cfg.app_args.is_empty() {
        args.push("--".to_string());
        args.extend(cfg.app_args.iter().cloned());
    }
    args
}

/// Runs the app with `cargo run` and automatically rebuilds & relaunches on file edits.
pub fn run_restart(cfg: &ResolvedRunConfig) -> Result<(), CliError> {
    let initial = cfg.clone();
    run_restart_with_reloader(initial, || Ok(cfg.clone()))
}

/// Runs watch-and-restart mode, reloading `ResolvedRunConfig` on each restart so edits to
/// `Cargo.toml` or `Hobel.toml` take effect immediately.
pub fn run_restart_with_reloader<F>(
    mut cfg: ResolvedRunConfig,
    mut reload_cfg: F,
) -> Result<(), CliError>
where
    F: FnMut() -> Result<ResolvedRunConfig, CliError>,
{
    println!("hobel run: watch-and-restart for `{}`", cfg.package);

    let mut cache = FileCache::default();
    let mut first_run = true;
    let handoff = DevStateHandoff::from_env().ok();

    loop {
        if !first_run {
            match reload_cfg() {
                Ok(updated) => cfg = updated,
                Err(err) => {
                    eprintln!(
                        "hobel run: keeping previous config after reload error: {}",
                        err.message
                    );
                }
            }
        }
        first_run = false;

        let layout = discover_layout(&cfg.meta.manifest_path)?;
        let tokens = TokenServer::for_run(&cfg)?;
        let sources = || {
            let mut files = layout.source_entries();
            if let Some(server) = &tokens {
                server.exclude(&mut files);
            }
            files
        };
        let registered = sources();
        let mut changes = tokens.as_ref().filter(|t| t.registers_literals()).map(|server| {
            let mut files = layout.source_entries();
            let mut watcher = super::hot::changes::SourceWatch::new(&files);
            watcher.exclude(&mut files, server);
            watcher
        });
        let baseline = scan_sources(&mut cache, &registered).map_err(|err| {
            CliError::new(format!("failed to scan project files: {err}"))
        })?;

        let cargo_args = build_cargo_run_args(&cfg);
        let mut cmd = Command::new("cargo");
        cmd.args(&cargo_args).current_dir(&cfg.meta.crate_dir);
        if let Some(target_dir) = &cfg.target_dir {
            cmd.env("CARGO_TARGET_DIR", target_dir);
        }
        apply_define_envs(&mut cmd, &cfg.app.defines);
        if let Some(h) = &handoff {
            h.apply_env(&mut cmd);
        }

        if let Some(server) = &tokens {
            server.apply_env(&mut cmd);
        }
        let mut child = ChildGuard::spawn(&mut cmd)
            .map_err(|err| CliError::new(format!("failed to invoke cargo run: {err}")))?;

        let mut current = if changes.is_some() {baseline.clone()} else {Default::default()};
        let mut waiting_after_error = false;

        loop {
            if !waiting_after_error
                && let Some(status) = child
                    .try_wait()
                    .map_err(|err| CliError::new(format!("failed waiting on cargo run: {err}")))?
            {
                if status.success() {
                    return Ok(());
                }
                eprintln!(
                    "hobel run: process exited with status {}; waiting for file changes (Ctrl+C to quit)...",
                    status.code().unwrap_or(1)
                );
                waiting_after_error = true;
            }

            if let Some(watcher) = changes.as_mut() {
                if !watcher.refresh(&layout, &mut cache, &mut current) {
                    continue;
                }
                if !waiting_after_error && tokens.as_ref().is_some_and(|server| {
                    server.keep_running(&cfg, false, &registered, &baseline, &current)
                }) {
                    continue;
                }
            } else {
                thread::sleep(POLL_INTERVAL);
                let Ok(next) = scan_sources(&mut cache, &sources()) else {
                    continue;
                };
                current = next;
            }
            let diff = diff_snapshots(&baseline, &current);
            if !diff.is_empty() {
                let changed = diff.all_changed();
                let preview = if changed.len() <= 3 {
                    changed.join(", ")
                } else {
                    format!(
                        "{} (+{} more)",
                        changed[..3].join(", "),
                        changed.len() - 3
                    )
                };
                println!("hobel run: changed {preview}; rebuilding...");
                if let Some(h) = &handoff {
                    h.request_save();
                }
                child.stop();
                break;
            }
        }
    }
}
