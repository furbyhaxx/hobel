use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use super::tree::Tree;
use super::{View, io_error};
use crate::CliError;
use crate::args::ReviewArgs;
use crate::build_cmd::apply_define_envs;
use crate::cargo_meta::{WorkspaceMeta, find_manifest, load_workspace_meta};
use crate::config::{ResolvedRunConfig, RunOverrides, resolve_workspace_run};

pub(super) struct App {
    exe: PathBuf,
    defines: BTreeMap<String, String>,
    pub root: PathBuf,
    pub out: PathBuf,
}

impl App {
    pub fn resolve(opts: &ReviewArgs) -> Result<Self, CliError> {
        let cwd = env::current_dir().map_err(|e| io_error(Path::new("."), e))?;
        if let Some(exe) = &opts.exe {
            let exe = fs::canonicalize(exe).map_err(|e| io_error(exe, e))?;
            if opts.manifest_path.is_none()
                && opts.package.is_none()
                && !cwd.join("Cargo.toml").is_file()
            {
                return Ok(Self {
                    exe,
                    out: opts
                        .out
                        .clone()
                        .unwrap_or_else(|| cwd.join("target/hobel-review")),
                    root: cwd,
                    defines: BTreeMap::new(),
                });
            }
        }
        let manifest = find_manifest(opts.manifest_path.as_deref(), &cwd)?;
        let ws = load_workspace_meta(&manifest)?;
        let out = opts
            .out
            .clone()
            .unwrap_or_else(|| ws.target_dir.join("hobel-review"));
        if let Some(exe) = &opts.exe {
            let root = if opts.package.is_none()
                && ws.packages.len() > 1
                && !ws.packages.iter().any(|p| p.manifest_path == manifest)
            {
                ws.workspace_root
            } else {
                ws.select_package(opts.package.as_deref(), &manifest)?
                    .crate_dir
                    .clone()
            };
            return Ok(Self {
                exe: cwd.join(exe),
                root,
                out,
                defines: BTreeMap::new(),
            });
        }
        let overrides = RunOverrides {
            package: opts.package.clone(),
            bin: opts.bin.clone(),
            features: opts.features.clone(),
            no_default_features: opts.no_default_features,
            flavor: opts.flavor.clone(),
            ..Default::default()
        };
        let cfg = resolve_workspace_run(&overrides, &manifest, &ws)?;
        let exe = build(&ws, &cfg, opts.example.as_deref())?;
        Ok(Self {
            exe,
            root: cfg.meta.crate_dir,
            out,
            defines: cfg.app.defines,
        })
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(&self.exe);
        apply_define_envs(&mut cmd, &self.defines);
        cmd
    }

    pub fn scenes(&self) -> Result<Vec<String>, CliError> {
        let result = self
            .command()
            .arg("--list-scenes")
            .output()
            .map_err(|e| io_error(&self.exe, e))?;
        if !result.status.success() {
            return Err(io_error(
                &self.exe,
                format!(
                    "--list-scenes failed ({}): {}",
                    result.status,
                    String::from_utf8_lossy(&result.stderr)
                ),
            ));
        }
        let stdout = String::from_utf8(result.stdout).map_err(|e| io_error(&self.exe, e))?;
        Ok(stdout
            .lines()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect())
    }

    pub fn capture(&self, view: View<'_>) -> Result<Tree, CliError> {
        let mut cmd = self.command();
        if view.scene != "default" {
            cmd.arg("--scene").arg(view.scene);
        }
        if view.device == "desktop" {
            cmd.args(["--size", "1280x800"]);
        } else {
            cmd.args(["--mobile", view.device]);
        }
        let tree = view.path(&self.out, "json");
        let result = cmd
            .args(["--settle", "--theme", view.theme, "--snap"])
            .arg(view.path(&self.out, "png"))
            .arg("--tree")
            .arg(&tree)
            .output()
            .map_err(|e| io_error(&self.exe, e))?;
        if !result.status.success() {
            return Err(io_error(
                &tree,
                format!(
                    "capture failed ({}): {}",
                    result.status,
                    String::from_utf8_lossy(&result.stderr)
                ),
            ));
        }
        let bytes = fs::read(&tree).map_err(|e| io_error(&tree, e))?;
        serde_json::from_slice(&bytes).map_err(|e| io_error(&tree, e))
    }
}

pub(super) fn select<'a>(
    named: &'a [String],
    requested: &'a [String],
) -> Result<Vec<&'a str>, CliError> {
    let mut scenes = Vec::new();
    let names = if requested.is_empty() {
        scenes.push("default");
        named
    } else {
        requested
    };
    for scene in names {
        if scene != "default" && !named.contains(scene) {
            return Err(CliError::usage(format!(
                "unknown scene '{scene}'; choose default or {}",
                named.join(", ")
            )));
        }
        if scene.is_empty()
            || scene.contains(['/', '\\', ':'])
            || scene.chars().any(char::is_control)
            || scene.starts_with('-')
        {
            return Err(CliError::new(format!(
                "unsafe scene name for capture: {scene:?}"
            )));
        }
        if !scenes.contains(&scene.as_str()) {
            scenes.push(scene);
        }
    }
    Ok(scenes)
}

fn build(
    ws: &WorkspaceMeta,
    cfg: &ResolvedRunConfig,
    example: Option<&str>,
) -> Result<PathBuf, CliError> {
    let pkg = ws.select_package(Some(&cfg.package), &cfg.meta.manifest_path)?;
    let mut cmd = Command::new(&ws.cargo_bin);
    cmd.args([
        "build",
        "--quiet",
        "--message-format=json-render-diagnostics",
        "--manifest-path",
    ])
    .arg(&pkg.manifest_path)
    .arg("-p")
    .arg(&cfg.package);
    let target = if let Some(name) = example {
        cmd.arg("--example");
        name
    } else {
        cmd.arg("--bin");
        let mut bins = pkg.targets.iter().filter(|t| t.is_bin);
        let first = bins.next();
        cfg.bin
            .as_deref()
            .or(pkg.default_run.as_deref())
            .or_else(|| {
                first
                    .filter(|_| bins.next().is_none())
                    .map(|b| b.name.as_str())
            })
            .ok_or_else(|| CliError::usage("select a runnable target with --bin or --example"))?
    };
    cmd.arg(target);
    if cfg.no_default_features {
        cmd.arg("--no-default-features");
    }
    if !cfg.features.is_empty() {
        cmd.arg("--features").arg(cfg.features.join(","));
    }
    apply_define_envs(&mut cmd, &cfg.app.defines);
    let output = cmd.output().map_err(|e| io_error(&pkg.manifest_path, e))?;
    if !output.status.success() {
        return Err(CliError::new(format!(
            "cargo build failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    output
        .stdout
        .rsplit(|&b| b == b'\n')
        .filter_map(|line| serde_json::from_slice::<serde_json::Value>(line).ok())
        .find_map(|msg| {
            if msg["reason"] != "compiler-artifact" || msg["target"]["name"] != target {
                return None;
            }
            msg["executable"].as_str().map(PathBuf::from)
        })
        .ok_or_else(|| {
            CliError::new(format!(
                "cargo did not produce an executable for '{target}'"
            ))
        })
}
