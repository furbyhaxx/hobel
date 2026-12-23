//! Captures the build revision, its published source and the workspace's `[patch.crates-io]` list.

#[allow(dead_code)]
#[path = "src/git_rev.rs"]
mod git_rev;

use std::fs;
use std::path::PathBuf;

const FALLBACK_PATCHES: &[&str] = &[
    "wgpu-hal",
    "naga",
    "winit",
    "sctk-adwaita",
    "parley_engine",
    "accesskit_windows",
    "accesskit_atspi_common",
    "accesskit_unix",
    "accesskit_macos",
    "accesskit_android",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo::rerun-if-env-changed=HOBEL_CLI_REV");
    println!("cargo::rerun-if-env-changed=HOBEL_REPO_URL");
    println!("cargo::rerun-if-changed=src/git_rev.rs");

    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let root_manifest = manifest_dir.join("../../Cargo.toml");

    let patches = if root_manifest.is_file() {
        println!("cargo::rerun-if-changed={}", root_manifest.display());
        fs::read_to_string(&root_manifest)
            .ok()
            .map(|text| parse_patch_keys(&text))
            .filter(|keys| !keys.is_empty())
            .unwrap_or_else(|| FALLBACK_PATCHES.iter().map(|s| (*s).to_string()).collect())
    } else {
        FALLBACK_PATCHES.iter().map(|s| (*s).to_string()).collect()
    };

    println!(
        "cargo::rustc-env=HOBEL_DEFAULT_PATCHES={}",
        patches.join(",")
    );

    let env_rev = std::env::var_os("HOBEL_CLI_REV")
        .and_then(|v| v.into_string().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let upstream = git_rev::upstream_dev_rev(&manifest_dir);
    for path in &upstream.watch_paths {
        println!("cargo::rerun-if-changed={}", path.display());
    }
    let build_rev = git_rev::git_head_rev(&manifest_dir).unwrap_or_default();
    let override_url = std::env::var_os("HOBEL_REPO_URL")
        .and_then(|v| v.into_string().ok())
        .filter(|s| !s.trim().is_empty())
        .map(|url| git_rev::repository_url(&url).ok_or("HOBEL_REPO_URL must be a network Git URL"))
        .transpose()?;
    let url = override_url
        .or(upstream.url)
        .unwrap_or_else(|| env!("CARGO_PKG_REPOSITORY").into());
    let default_rev = env_rev.or(upstream.rev).unwrap_or_default();
    println!("cargo::rustc-env=HOBEL_DEFAULT_REPO_URL={url}");
    println!("cargo::rustc-env=HOBEL_BUILD_REV={build_rev}");
    println!("cargo::rustc-env=HOBEL_DEFAULT_REV={default_rev}");

    let ws_root = if root_manifest.is_file() {
        root_manifest
            .parent()
            .and_then(|p| fs::canonicalize(p).ok())
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    } else {
        String::new()
    };
    println!("cargo::rustc-env=HOBEL_WORKSPACE_ROOT={ws_root}");
    embed_skills(&manifest_dir)
}

fn embed_skills(manifest_dir: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let skills_root = manifest_dir.join("../../.agents/skills");
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").ok_or("OUT_DIR not set")?);
    let dest = out_dir.join("embedded_skills.rs");

    let mut entries: Vec<(String, String, PathBuf)> = Vec::new();
    if skills_root.is_dir() {
        println!("cargo::rerun-if-changed={}", skills_root.display());
        let mut skill_dirs: Vec<PathBuf> = fs::read_dir(&skills_root)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .filter(|p| {
                p.file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| n == "hobel" || n.starts_with("hobel-"))
            })
            .collect();
        skill_dirs.sort();

        for dir in skill_dirs {
            let name = dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            let skill_md = dir.join("SKILL.md");
            if skill_md.is_file() {
                println!("cargo::rerun-if-changed={}", skill_md.display());
                entries.push((name.clone(), "SKILL.md".to_string(), skill_md));
            }
            let refs_dir = dir.join("references");
            if refs_dir.is_dir() {
                println!("cargo::rerun-if-changed={}", refs_dir.display());
                let mut ref_files: Vec<PathBuf> = fs::read_dir(&refs_dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("md"))
                    .collect();
                ref_files.sort();
                for rf in ref_files {
                    println!("cargo::rerun-if-changed={}", rf.display());
                    let rel = format!(
                        "references/{}",
                        rf.file_name().and_then(|s| s.to_str()).unwrap_or("")
                    );
                    entries.push((name.clone(), rel, rf));
                }
            }
        }
    }

    let mut out = String::from(
        "pub struct EmbeddedSkillFile {\n    pub skill: &'static str,\n    pub rel_path: &'static str,\n    pub content: &'static str,\n}\n\npub const EMBEDDED_SKILL_FILES: &[EmbeddedSkillFile] = &[\n",
    );
    for (skill, rel, abs) in &entries {
        let canonical = fs::canonicalize(abs).unwrap_or_else(|_| abs.clone());
        let path_str = canonical.to_string_lossy().replace('\\', "/");
        out.push_str(&format!(
            "    EmbeddedSkillFile {{ skill: {skill:?}, rel_path: {rel:?}, content: include_str!({path_str:?}) }},\n"
        ));
    }
    out.push_str("];\n");
    fs::write(&dest, out)?;
    Ok(())
}

fn parse_patch_keys(toml_text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut in_patch = false;
    for raw in toml_text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            in_patch = line == "[patch.crates-io]";
            continue;
        }
        if in_patch && let Some((key, _)) = line.split_once('=') {
            let key = key.trim().trim_matches('"').trim_matches('\'');
            if !key.is_empty() {
                keys.push(key.to_string());
            }
        }
    }
    keys
}
