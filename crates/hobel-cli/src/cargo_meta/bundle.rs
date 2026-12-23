//! Build-only dependency metadata. Routine workspace discovery stays on --no-deps.
use super::{CliError, resolve_cargo};
use crate::args::{BuildArgs, BuildTarget};
use crate::config::HobelConfig;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Declaration {
    assets: BTreeMap<String, PathBuf>,
    android: Android,
    ios: Ios,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Android {
    permissions: Vec<String>,
    deny_permissions: Vec<String>,
    min_sdk: Option<u32>,
    kotlin_src: Vec<PathBuf>,
    gradle: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Ios {
    plist: BTreeMap<String, String>,
    swift_src: Vec<PathBuf>,
    frameworks: Vec<String>,
}

#[derive(Default)]
pub(crate) struct Bundle {
    assets: BTreeMap<String, PathBuf>,
    permissions: BTreeSet<String>,
    denied: BTreeSet<String>,
    min_sdk: u32,
    kotlin: BTreeSet<PathBuf>,
    gradle: BTreeMap<String, String>,
    plist: BTreeMap<String, String>,
    swift: BTreeSet<PathBuf>,
    frameworks: BTreeSet<String>,
}

fn source(base: &Path, path: &Path, directory: bool) -> Result<PathBuf, CliError> {
    let fail = || {
        CliError::new(format!(
            "expected {} inside {}: {}",
            if directory { "directory" } else { "file" },
            base.display(),
            path.display()
        ))
    };
    if path.is_absolute() {
        return Err(fail());
    }
    let root = base.canonicalize().map_err(|_| fail())?;
    let full = root.join(path).canonicalize().map_err(|_| fail())?;
    if !full.starts_with(&root)
        || !(if directory {
            full.is_dir()
        } else {
            full.is_file()
        })
    {
        return Err(fail());
    }
    // Keep ordinary absolute paths for external packagers on Windows.
    Ok(base.join(path))
}

fn permission(s: String) -> String {
    if s.contains('.') {
        s
    } else {
        format!("android.permission.{s}")
    }
}

fn identifier(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl Bundle {
    fn merge(
        &mut self,
        base: &Path,
        decl: Declaration,
        target: BuildTarget,
    ) -> Result<(), CliError> {
        for (id, path) in decl.assets {
            if id.trim().is_empty() || self.assets.contains_key(&id) {
                return Err(CliError::new(format!("empty or duplicate asset ID {id:?}")));
            }
            self.assets.insert(id, source(base, &path, false)?);
        }
        if matches!(target, BuildTarget::Apk | BuildTarget::Aab) {
            let android = decl.android;
            self.min_sdk = self.min_sdk.max(android.min_sdk.unwrap_or(0));
            self.permissions
                .extend(android.permissions.into_iter().map(permission));
            self.denied
                .extend(android.deny_permissions.into_iter().map(permission));
            for path in android.kotlin_src {
                self.kotlin.insert(source(base, &path, true)?);
            }
            for spec in android.gradle {
                let parts: Vec<_> = spec.split(':').collect();
                if parts.len() != 3
                    || parts.iter().any(|s| {
                        s.is_empty()
                            || !s.bytes().all(|b| {
                                b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_')
                            })
                    })
                {
                    return Err(CliError::new(format!(
                        "expected a fixed group:artifact:version Gradle dependency: {spec}"
                    )));
                }
                let key = format!("{}:{}", parts[0], parts[1]);
                if let Some(previous) = self.gradle.insert(key.clone(), spec.clone())
                    && previous != spec
                {
                    return Err(CliError::new(format!(
                        "conflicting Gradle versions for {key}: {previous} and {spec}"
                    )));
                }
            }
        }
        if matches!(target, BuildTarget::Ios | BuildTarget::Ipa) {
            for (key, value) in decl.ios.plist {
                if !identifier(&key) || self.plist.get(&key).is_some_and(|old| old != &value) {
                    return Err(CliError::new(format!(
                        "invalid or conflicting Info.plist key {key}"
                    )));
                }
                self.plist.insert(key, value);
            }
            for name in decl.ios.frameworks {
                if !identifier(&name) {
                    return Err(CliError::new(format!("invalid framework name {name}")));
                }
                self.frameworks.insert(name);
            }
            for path in decl.ios.swift_src {
                if path.extension().is_none_or(|s| s != "swift") {
                    return Err(CliError::new("swift_src requires individual .swift files"));
                }
                self.swift.insert(source(base, &path, false)?);
            }
        }
        Ok(())
    }

    fn merge_graph(
        &mut self,
        meta: &Value,
        seen: &mut BTreeSet<String>,
        target: BuildTarget,
        example: bool,
    ) -> Result<(), CliError> {
        let graph = &meta["resolve"];
        let root = graph["root"]
            .as_str()
            .ok_or_else(|| CliError::new("cargo metadata did not select an app package"))?;
        let mut pending = vec![root];
        let nodes: BTreeMap<_, _> = graph["nodes"]
            .as_array()
            .ok_or_else(|| CliError::new("missing cargo resolve nodes"))?
            .iter()
            .filter_map(|n| Some((n["id"].as_str()?, n)))
            .collect();
        let mut reachable = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if !reachable.insert(id) {
                continue;
            }
            let node = nodes
                .get(id)
                .ok_or_else(|| CliError::new(format!("missing cargo resolve node {id}")))?;
            for dep in node["deps"].as_array().into_iter().flatten() {
                if dep["dep_kinds"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|k| k["kind"].is_null() || (example && id == root && k["kind"] == "dev"))
                    && let Some(pkg) = dep["pkg"].as_str()
                {
                    pending.push(pkg);
                }
            }
        }
        let packages: BTreeMap<_, _> = meta["packages"]
            .as_array()
            .ok_or_else(|| CliError::new("missing cargo packages"))?
            .iter()
            .filter_map(|p| Some((p["id"].as_str()?, p)))
            .collect();
        for id in reachable {
            if !seen.insert(id.to_owned()) {
                continue;
            }
            let pkg = packages
                .get(id)
                .ok_or_else(|| CliError::new(format!("missing cargo package {id}")))?;
            let value = &pkg["metadata"]["hobel"];
            if value.is_null() {
                continue;
            }
            let base = pkg["manifest_path"]
                .as_str()
                .and_then(|p| Path::new(p).parent())
                .ok_or_else(|| CliError::new("missing package manifest"))?;
            let declaration: Declaration = serde_json::from_value(value.clone())
                .map_err(|e| CliError::new(format!("{id} [package.metadata.hobel]: {e}")))?;
            self.merge(base, declaration, target)
                .map_err(|e| CliError::new(format!("{id} [package.metadata.hobel]: {e}")))?;
        }
        Ok(())
    }

    /// The standalone packager defaults to ARM64. A run with automatic
    /// device selection can use either ABI, so it keeps the union until
    /// the packager has selected a device.
    pub(crate) fn discover_build(
        opts: &BuildArgs,
        manifest: &Path,
        config: &HobelConfig,
        flavor: &[String],
    ) -> Result<Self, CliError> {
        if matches!(opts.target, BuildTarget::Apk | BuildTarget::Aab)
            && opts.abi.is_none()
            && config.build.android.abis.is_empty()
        {
            let mut selected = opts.clone();
            selected.abi = Some(
                std::env::var_os("HOBEL_ANDROID_DEFAULT_ABI")
                    .and_then(|v| v.into_string().ok())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "arm64-v8a".into()),
            );
            return Self::discover(&selected, manifest, config, flavor);
        }
        Self::discover(opts, manifest, config, flavor)
    }

    pub(crate) fn discover(
        opts: &BuildArgs,
        manifest: &Path,
        config: &HobelConfig,
        flavor: &[String],
    ) -> Result<Self, CliError> {
        use BuildTarget::*;
        let build = &config.build;
        let mut features = match opts.target {
            Desktop => build.desktop.features.clone(),
            Web => build.web.features.clone(),
            Apk | Aab => build.android.features.clone(),
            Ios | Ipa => build.ios.features.clone(),
            Macos => [build.desktop.features.clone(), build.macos.features.clone()].concat(),
        };
        features.extend_from_slice(flavor);
        features.extend_from_slice(&opts.features);
        let targets: &[&str] =
            match opts.target {
                Web => &["wasm32-unknown-unknown"],
                Ios => &["aarch64-apple-ios-sim"],
                Ipa => &["aarch64-apple-ios"],
                Apk | Aab => match opts.abi.as_deref().or_else(|| {
                    (build.android.abis.len() == 1).then(|| build.android.abis[0].as_str())
                }) {
                    Some("x86_64") => &["x86_64-linux-android"],
                    Some("arm64-v8a") => &["aarch64-linux-android"],
                    _ => &["aarch64-linux-android", "x86_64-linux-android"],
                },
                Desktop | Macos => &["host-tuple"],
            };
        let mut seen = BTreeSet::new();
        let mut bundle = Self::default();
        for target in targets {
            let mut cmd = Command::new(resolve_cargo());
            cmd.args([
                "metadata",
                "--format-version",
                "1",
                "--filter-platform",
                target,
                "--manifest-path",
            ])
            .arg(manifest);
            if opts.no_default_features {
                cmd.arg("--no-default-features");
            }
            if !features.is_empty() {
                cmd.arg("--features").arg(features.join(","));
            }
            let output = cmd
                .output()
                .map_err(|e| CliError::new(format!("cargo metadata: {e}")))?;
            if !output.status.success() {
                return Err(CliError::new(format!(
                    "cargo metadata failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                )));
            }
            let meta = serde_json::from_slice(&output.stdout)
                .map_err(|e| CliError::new(format!("invalid cargo metadata: {e}")))?;
            bundle.merge_graph(&meta, &mut seen, opts.target, opts.example.is_some())?;
        }
        if matches!(opts.target, Apk | Aab) {
            bundle.validate_sdk(build.android.min_sdk)?;
            bundle.validate_permissions(&config.app.capabilities.android_permissions)?;
        }
        Ok(bundle)
    }

    fn validate_sdk(&mut self, app: Option<u32>) -> Result<(), CliError> {
        if let Some(min) = app {
            if min < self.min_sdk {
                return Err(CliError::new(format!(
                    "Android min_sdk {min} is below dependency requirement {}",
                    self.min_sdk
                )));
            }
            self.min_sdk = min;
        }
        // A library that supports older releases imposes no extra constraint.
        if app.is_none() && self.min_sdk < 26 {
            self.min_sdk = 0;
        }
        Ok(())
    }

    fn validate_permissions(&self, app: &[String]) -> Result<(), CliError> {
        let mut requested = self.permissions.clone();
        requested.extend(app.iter().cloned().map(permission));
        if let Some(name) = self.denied.intersection(&requested).next() {
            return Err(CliError::new(format!(
                "conflicting Android permission {name}: both requested and denied"
            )));
        }
        Ok(())
    }
}

#[path = "bundle_assets.rs"]
mod assets;
#[cfg(test)]
#[path = "bundle_tests.rs"]
mod tests;
