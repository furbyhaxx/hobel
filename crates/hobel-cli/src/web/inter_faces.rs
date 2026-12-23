//! Copies the full Inter faces beside `app.js`.
//!
//! The default web fonts embed Inter cut to Latin, Greek and Cyrillic and fetch the full faces once
//! the first frame is up. Dep-info names them when Hobel is a path dependency; Cargo leaves git and
//! registry crates out of dep-info, so those are found through the resolved dependency graph.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::CliError;

const FACES: [&str; 3] = ["Inter-Regular.ttf", "Inter-Medium.ttf", "Inter-SemiBold.ttf"];

/// Copies the faces into `dest`. `metadata` resolves the build's dependencies and is only called
/// when Hobel comes from git or a registry.
pub(super) fn copy(
    dep_file: &Path,
    workspace_root: &Path,
    dest: &Path,
    package: &str,
    example: bool,
    metadata: impl FnOnce() -> Result<Value, CliError>,
) -> Result<(), CliError> {
    let from_dep_info = fs::read_to_string(dep_file).ok().and_then(|text| in_dep_info(&text, workspace_root));
    let dir = match from_dep_info {
        Some(dir) => Some(dir),
        None if hobel_is_fetched(workspace_root) => in_metadata(&metadata()?, package, example)?,
        None => None,
    };
    let Some(dir) = dir else { return Ok(()) };
    for face in FACES {
        let src = dir.join(face);
        if !src.is_file() {
            return Err(CliError::new(format!("missing Hobel full Inter face: {}", src.display())));
        }
        fs::copy(&src, dest.join(face))
            .map_err(|e| CliError::new(format!("failed to copy {}: {e}", src.display())))?;
    }
    Ok(())
}

fn in_dep_info(text: &str, workspace_root: &Path) -> Option<PathBuf> {
    let normalized = text.replace("\\ ", "\u{001c}").replace('\\', "/");
    normalized.split_whitespace().find_map(|token| {
        let clean = token.replace('\u{001c}', " ");
        let dir = clean.trim_end_matches(':').strip_suffix("/first/Inter-Regular.ttf")?;
        (dir.ends_with("/assets/web") || dir == "assets/web").then(|| workspace_root.join(dir))
    })
}

fn hobel_is_fetched(workspace_root: &Path) -> bool {
    let Ok(text) = fs::read_to_string(workspace_root.join("Cargo.lock")) else { return false };
    let Ok(lock) = text.parse::<toml_edit::DocumentMut>() else { return false };
    lock.get("package").and_then(|p| p.as_array_of_tables()).is_some_and(|packages| {
        packages
            .iter()
            .any(|p| p.get("name").and_then(|n| n.as_str()) == Some("hobel") && p.contains_key("source"))
    })
}

fn in_metadata(meta: &Value, package: &str, example: bool) -> Result<Option<PathBuf>, CliError> {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let packages = list(&meta["packages"]);
    let nodes = list(&meta["resolve"]["nodes"]);
    let members = list(&meta["workspace_members"]);
    let root = packages
        .iter()
        .find(|p| p["name"] == package && members.contains(&p["id"]))
        .ok_or_else(|| CliError::new(format!("package '{package}' is not in cargo metadata")))?;

    let mut seen = BTreeSet::from([root["id"].as_str().unwrap_or_default()]);
    let mut todo: Vec<&str> = seen.iter().copied().collect();
    let mut dirs = BTreeSet::new();
    while let Some(id) = todo.pop() {
        let Some(node) = nodes.iter().find(|n| n["id"] == id) else { continue };
        if let Some(hobel) = packages.iter().find(|p| p["id"] == id && p["name"] == "hobel" && !p["source"].is_null())
            && node["features"].as_array().is_some_and(|f| f.iter().any(|f| f == "embedded-fonts"))
            && let Some(dir) = hobel["manifest_path"].as_str().and_then(|m| Path::new(m).parent())
        {
            dirs.insert(dir.join("assets/web"));
        }
        let with_dev = example && root["id"] == id;
        for dep in node["deps"].as_array().into_iter().flatten() {
            let linked = dep["dep_kinds"].as_array().is_none_or(|kinds| {
                kinds.iter().any(|k| k["kind"].is_null() || (with_dev && k["kind"] == "dev"))
            });
            if linked
                && let Some(pkg) = dep["pkg"].as_str()
                && seen.insert(pkg)
            {
                todo.push(pkg);
            }
        }
    }
    if dirs.len() > 1 {
        return Err(CliError::new("the app links more than one Hobel; pin one revision for every Hobel crate"));
    }
    Ok(dirs.pop_first())
}

#[cfg(test)]
#[path = "inter_faces_tests.rs"]
mod tests;
