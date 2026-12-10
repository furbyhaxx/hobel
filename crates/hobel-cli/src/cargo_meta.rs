//! Cargo workspace and package discovery powered by `cargo metadata`.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;
use toml_edit::DocumentMut;

use crate::CliError;

/// Resolved Cargo target kind inside a package.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    Lib,
    Cdylib,
    Bin,
    Example,
}

/// One Cargo target inside a workspace package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoTarget {
    pub name: String,
    pub src_path: PathBuf,
    pub is_bin: bool,
    pub is_lib: bool,
    pub is_cdylib: bool,
    pub is_example: bool,
}

/// Metadata for one workspace member package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageMeta {
    pub name: String,
    pub version: String,
    pub manifest_path: PathBuf,
    pub crate_dir: PathBuf,
    pub default_run: Option<String>,
    pub features: BTreeSet<String>,
    pub targets: Vec<CargoTarget>,
    pub workspace_deps: Vec<String>,
}

impl PackageMeta {
    /// Returns `true` when `[features]` defines `hot`.
    pub fn has_hot_feature(&self) -> bool {
        self.features.contains("hot")
    }

    /// Returns `name@version` when a version is present.
    pub fn package_spec(&self) -> String {
        if self.version.is_empty() {
            self.name.clone()
        } else {
            format!("{}@{}", self.name, self.version)
        }
    }
}

/// Full Cargo workspace snapshot loaded via `cargo metadata --no-deps`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceMeta {
    pub cargo_bin: String,
    pub workspace_root: PathBuf,
    pub target_dir: PathBuf,
    pub has_hot_profile: bool,
    pub packages: Vec<PackageMeta>,
    pub member_dirs: Vec<PathBuf>,
}

impl WorkspaceMeta {
    /// Finds a workspace package by exact name.
    pub fn package(&self, name: &str) -> Option<&PackageMeta> {
        self.packages.iter().find(|p| p.name == name)
    }

    /// Selects the active package from an optional `--package` override or `manifest_path`.
    pub fn select_package(
        &self,
        explicit_package: Option<&str>,
        manifest_path: &Path,
    ) -> Result<&PackageMeta, CliError> {
        if let Some(pkg_name) = explicit_package {
            return self.package(pkg_name).ok_or_else(|| {
                CliError::new(format!(
                    "package '{pkg_name}' is not a member of workspace {}",
                    self.workspace_root.display()
                ))
            });
        }
        let canon = canonical_or_self(manifest_path)?;
        if let Some(pkg) = self.packages.iter().find(|p| p.manifest_path == canon) {
            return Ok(pkg);
        }
        if self.packages.len() == 1 {
            return Ok(&self.packages[0]);
        }
        Err(CliError::new(format!(
            "{} is a virtual workspace with {} packages; pass -p/--package <name> or set `package` in Hobel.toml",
            manifest_path.display(),
            self.packages.len()
        )))
    }
}

/// Resolves the `cargo` executable from `CARGO`, `rustup which cargo`, or `"cargo"`.
pub fn resolve_cargo() -> String {
    if let Some(cargo) = env::var_os("CARGO").and_then(|v| v.into_string().ok())
        && !cargo.trim().is_empty()
    {
        return cargo;
    }
    if let Ok(out) = Command::new("rustup").args(["which", "cargo"]).output()
        && out.status.success()
    {
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !p.is_empty() {
            return p;
        }
    }
    "cargo".to_string()
}

/// Locates `Cargo.toml` from an explicit `--manifest-path` or by walking up from `start_dir`.
pub fn find_manifest(explicit: Option<&Path>, start_dir: &Path) -> Result<PathBuf, CliError> {
    if let Some(path) = explicit {
        let resolved = if path.is_absolute() {
            path.to_path_buf()
        } else {
            start_dir.join(path)
        };
        let resolved = if resolved.is_dir() {
            resolved.join("Cargo.toml")
        } else {
            resolved
        };
        if !resolved.is_file() {
            return Err(CliError::new(format!(
                "manifest not found: {}",
                resolved.display()
            )));
        }
        return canonical_or_self(&resolved);
    }

    let mut dir = start_dir.to_path_buf();
    loop {
        let candidate = dir.join("Cargo.toml");
        if candidate.is_file() {
            return canonical_or_self(&candidate);
        }
        if !dir.pop() {
            return Err(CliError::new(format!(
                "could not find Cargo.toml in {} or any parent directory (pass --manifest-path)",
                start_dir.display()
            )));
        }
    }
}

/// Runs `cargo metadata --format-version 1 --no-deps` for `manifest_path` and parses workspace state.
///
/// Falls back to a lightweight TOML reader when `manifest_path` points to a syntactically valid
/// standalone fixture whose path/git dependencies haven't been fetched yet (e.g. unit-test
/// temp dirs without real crates on disk).
pub fn load_workspace_meta(manifest_path: &Path) -> Result<WorkspaceMeta, CliError> {
    let manifest_path = canonical_or_self(manifest_path)?;
    let cargo_bin = resolve_cargo();
    let out = Command::new(&cargo_bin)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(&manifest_path)
        .stderr(Stdio::piped())
        .output();

    match out {
        Ok(o) if o.status.success() => parse_cargo_metadata(cargo_bin, &o.stdout),
        Ok(o) => {
            if let Ok(fallback) = fallback_from_toml(cargo_bin, &manifest_path) {
                return Ok(fallback);
            }
            let stderr = String::from_utf8_lossy(&o.stderr);
            Err(CliError::new(format!(
                "cargo metadata failed for {}: {}",
                manifest_path.display(),
                stderr.trim()
            )))
        }
        Err(err) => Err(CliError::new(format!("failed to run cargo metadata: {err}"))),
    }
}

fn parse_cargo_metadata(cargo_bin: String, stdout: &[u8]) -> Result<WorkspaceMeta, CliError> {
    let meta: Value = serde_json::from_slice(stdout)
        .map_err(|e| CliError::new(format!("invalid cargo metadata JSON: {e}")))?;

    let workspace_root = canonical_or_self(Path::new(
        meta["workspace_root"]
            .as_str()
            .ok_or_else(|| CliError::new("cargo metadata missing workspace_root"))?,
    ))?;
    let target_dir = canonical_or_self(Path::new(
        meta["target_directory"]
            .as_str()
            .ok_or_else(|| CliError::new("cargo metadata missing target_directory"))?,
    ))?;

    let raw_packages = meta["packages"]
        .as_array()
        .ok_or_else(|| CliError::new("cargo metadata missing packages"))?;

    let mut by_name: BTreeMap<String, &Value> = BTreeMap::new();
    for p in raw_packages {
        if let Some(name) = p["name"].as_str() {
            by_name.insert(name.to_string(), p);
        }
    }

    let mut packages = Vec::with_capacity(raw_packages.len());
    let mut member_dirs = Vec::with_capacity(raw_packages.len());

    for p in raw_packages {
        let name = p["name"]
            .as_str()
            .ok_or_else(|| CliError::new("package missing name"))?
            .to_string();
        let version = p["version"].as_str().unwrap_or("").to_string();
        let pkg_manifest = canonical_or_self(Path::new(
            p["manifest_path"]
                .as_str()
                .ok_or_else(|| CliError::new("package missing manifest_path"))?,
        ))?;
        let crate_dir = pkg_manifest
            .parent()
            .ok_or_else(|| CliError::new("package manifest has no parent"))?
            .to_path_buf();
        member_dirs.push(crate_dir.clone());

        let default_run = p["default_run"].as_str().map(ToString::to_string);
        let features = p["features"]
            .as_object()
            .map(|obj| obj.keys().cloned().collect::<BTreeSet<_>>())
            .unwrap_or_default();

        let mut targets = Vec::new();
        if let Some(arr) = p["targets"].as_array() {
            for t in arr {
                let Some(tname) = t["name"].as_str() else {
                    continue;
                };
                let src_path = t["src_path"]
                    .as_str()
                    .map(PathBuf::from)
                    .unwrap_or_default();
                let is_bin = has_json_str(t, "kind", "bin");
                let is_example = has_json_str(t, "kind", "example");
                let is_cdylib = has_json_str(t, "crate_types", "cdylib");
                let is_lib = is_cdylib
                    || has_json_str(t, "kind", "lib")
                    || has_json_str(t, "kind", "rlib");
                targets.push(CargoTarget {
                    name: tname.to_string(),
                    src_path,
                    is_bin,
                    is_lib,
                    is_cdylib,
                    is_example,
                });
            }
        }

        let workspace_deps = collect_workspace_deps(&name, &by_name);
        packages.push(PackageMeta {
            name,
            version,
            manifest_path: pkg_manifest,
            crate_dir,
            default_run,
            features,
            targets,
            workspace_deps,
        });
    }

    let has_hot_profile = manifest_has_hot_profile(&workspace_root.join("Cargo.toml"));

    Ok(WorkspaceMeta {
        cargo_bin,
        workspace_root,
        target_dir,
        has_hot_profile,
        packages,
        member_dirs,
    })
}

fn collect_workspace_deps(root_pkg: &str, by_name: &BTreeMap<String, &Value>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut todo = vec![root_pkg.to_string()];
    while let Some(cur) = todo.pop() {
        if let Some(p) = by_name.get(&cur)
            && let Some(deps) = p["dependencies"].as_array()
        {
            for d in deps {
                if d["kind"].is_null()
                    && d.get("path").and_then(Value::as_str).is_some()
                    && let Some(dn) = d["name"].as_str()
                    && by_name.contains_key(dn)
                    && seen.insert(dn.to_string())
                {
                    todo.push(dn.to_string());
                }
            }
        }
    }
    seen.remove(root_pkg);
    seen.into_iter().collect()
}

fn has_json_str(val: &Value, key: &str, expected: &str) -> bool {
    val[key]
        .as_array()
        .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some(expected)))
}

fn manifest_has_hot_profile(ws_manifest: &Path) -> bool {
    fs::read_to_string(ws_manifest)
        .ok()
        .and_then(|s| s.parse::<DocumentMut>().ok())
        .and_then(|doc| {
            doc.get("profile")
                .and_then(|p| p.as_table_like())
                .map(|t| t.contains_key("hobel-hot"))
        })
        .unwrap_or(false)
}

fn fallback_from_toml(cargo_bin: String, manifest_path: &Path) -> Result<WorkspaceMeta, CliError> {
    let text = fs::read_to_string(manifest_path)
        .map_err(|e| CliError::new(format!("failed to read {}: {e}", manifest_path.display())))?;
    let doc = text
        .parse::<DocumentMut>()
        .map_err(|e| CliError::new(format!("invalid TOML in {}: {e}", manifest_path.display())))?;
    let pkg = doc
        .get("package")
        .and_then(|i| i.as_table_like())
        .ok_or_else(|| CliError::new("no [package] table"))?;
    let name = pkg
        .get("name")
        .and_then(|i| i.as_str())
        .ok_or_else(|| CliError::new("missing package.name"))?
        .to_string();
    let crate_dir = manifest_path
        .parent()
        .ok_or_else(|| CliError::new("no parent"))?
        .to_path_buf();
    let workspace_root = find_workspace_root(&crate_dir)?;
    let version = pkg
        .get("version")
        .and_then(|i| i.as_str())
        .unwrap_or("0.1.0")
        .to_string();
    let features = doc
        .get("features")
        .and_then(|i| i.as_table_like())
        .map(|t| t.iter().map(|(k, _)| k.to_string()).collect())
        .unwrap_or_default();
    let target_dir = env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace_root.join("target"));
    let has_hot_profile = manifest_has_hot_profile(&workspace_root.join("Cargo.toml"));

    let mut targets = Vec::new();
    let main_rs = crate_dir.join("src/main.rs");
    if main_rs.is_file() {
        targets.push(CargoTarget {
            name: name.clone(),
            src_path: main_rs,
            is_bin: true,
            is_lib: false,
            is_cdylib: false,
            is_example: false,
        });
    }
    let lib_rs = crate_dir.join("src/lib.rs");
    if lib_rs.is_file() {
        let is_cdylib = doc
            .get("lib")
            .and_then(|l| l.as_table_like())
            .and_then(|l| l.get("crate-type"))
            .and_then(|c| c.as_array())
            .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some("cdylib")));
        targets.push(CargoTarget {
            name: name.replace('-', "_"),
            src_path: lib_rs,
            is_bin: false,
            is_lib: true,
            is_cdylib,
            is_example: false,
        });
    }

    Ok(WorkspaceMeta {
        cargo_bin,
        workspace_root,
        target_dir,
        has_hot_profile,
        packages: vec![PackageMeta {
            name,
            version,
            manifest_path: manifest_path.to_path_buf(),
            crate_dir: crate_dir.clone(),
            default_run: pkg
                .get("default-run")
                .and_then(|i| i.as_str())
                .map(ToString::to_string),
            features,
            targets,
            workspace_deps: Vec::new(),
        }],
        member_dirs: vec![crate_dir],
    })
}

/// Finds the enclosing workspace root for `crate_dir`, or `crate_dir` itself if standalone.
pub fn find_workspace_root(crate_dir: &Path) -> Result<PathBuf, CliError> {
    let manifest_path = crate_dir.join("Cargo.toml");
    if let Ok(text) = fs::read_to_string(&manifest_path)
        && let Ok(doc) = text.parse::<DocumentMut>()
        && let Some(explicit) = doc
            .get("package")
            .and_then(|i| i.as_table_like())
            .and_then(|t| t.get("workspace"))
            .and_then(|i| i.as_str())
    {
        return canonical_or_self(&crate_dir.join(explicit));
    }

    let mut dir = crate_dir.to_path_buf();
    loop {
        let candidate = dir.join("Cargo.toml");
        if candidate.is_file()
            && let Ok(candidate_text) = fs::read_to_string(&candidate)
            && let Ok(candidate_doc) = candidate_text.parse::<DocumentMut>()
            && candidate_doc.get("workspace").is_some()
        {
            return canonical_or_self(&dir);
        }
        if !dir.pop() {
            return canonical_or_self(crate_dir);
        }
    }
}

/// Canonicalizes `path` when it exists on disk and strips Windows `\\?\` verbatim prefixes.
pub fn canonical_or_self(path: &Path) -> Result<PathBuf, CliError> {
    match fs::canonicalize(path) {
        Ok(canon) => Ok(strip_windows_verbatim(canon)),
        Err(_) => Ok(path.to_path_buf()),
    }
}

/// Strips the `\\?\` verbatim prefix that `std::fs::canonicalize` adds on Windows.
pub fn strip_windows_verbatim(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(s) = path.to_str()
            && let Some(stripped) = s.strip_prefix(r"\\?\")
        {
            if let Some(unc) = stripped.strip_prefix("UNC\\") {
                return PathBuf::from(format!(r"\\{unc}"));
            }
            return PathBuf::from(stripped);
        }
    }
    path
}
