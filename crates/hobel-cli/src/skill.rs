//! Embedded Hobel Agent Skill distribution (`hobel skill list` and `hobel skill install`).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::args::{SkillAction, SkillArgs};
use crate::CliError;

include!(concat!(env!("OUT_DIR"), "/embedded_skills.rs"));

/// Returns the sorted list of embedded skill names (`hobel`, `hobel-*`).
pub fn available_skills() -> Vec<&'static str> {
    let mut names = BTreeSet::new();
    for entry in EMBEDDED_SKILL_FILES {
        names.insert(entry.skill);
    }
    names.into_iter().collect()
}

/// Executes `hobel skill <list|install>`.
pub fn run(args: &SkillArgs) -> Result<(), CliError> {
    match &args.action {
        SkillAction::List => {
            let names = available_skills();
            if names.is_empty() {
                println!("No embedded skills available in this build.");
                return Ok(());
            }
            for name in names {
                let count = EMBEDDED_SKILL_FILES
                    .iter()
                    .filter(|f| f.skill == name)
                    .count();
                println!("{name:<20} ({count} file(s))");
            }
            Ok(())
        }
        SkillAction::Install {
            dir,
            global,
            only,
            claude_symlink,
        } => {
            let dest = resolve_install_dir(dir.as_deref(), *global)?;
            let installed = install_skills(&dest, only, *claude_symlink)?;
            println!(
                "Installed {} skill(s) into {}: {}",
                installed.len(),
                dest.display(),
                installed.join(", ")
            );
            if *claude_symlink {
                println!("Linked .claude/skills -> ../.agents/skills");
            }
            Ok(())
        }
    }
}

/// Resolves the target directory for `hobel skill install`.
pub fn resolve_install_dir(dir: Option<&Path>, global: bool) -> Result<PathBuf, CliError> {
    if let Some(custom) = dir {
        return Ok(custom.to_path_buf());
    }
    if global {
        let home = home_dir().ok_or_else(|| {
            CliError::new("cannot determine home directory (set HOME or pass --dir <path>)")
        })?;
        return Ok(home.join(".agents").join("skills"));
    }
    let cwd = std::env::current_dir()
        .map_err(|e| CliError::new(format!("cannot read current directory: {e}")))?;
    Ok(cwd.join(".agents").join("skills"))
}

/// Writes selected (or all) embedded skills as self-contained directories into `dest_root`.
/// Replaces any existing copy or symlink for each installed skill cleanly.
pub fn install_skills(
    dest_root: &Path,
    only: &[String],
    claude_symlink: bool,
) -> Result<Vec<String>, CliError> {
    let available = available_skills();
    if available.is_empty() {
        return Err(CliError::new(
            "no embedded Hobel skills found in this hobel-cli build",
        ));
    }

    let selected: Vec<&'static str> = if only.is_empty() {
        available
    } else {
        let mut out = Vec::new();
        for req in only {
            let Some(&matched) = available.iter().find(|&&name| name == req) else {
                return Err(CliError::usage(format!(
                    "unknown skill '{req}'; available: {}",
                    available.join(", ")
                )));
            };
            if !out.contains(&matched) {
                out.push(matched);
            }
        }
        out
    };

    fs::create_dir_all(dest_root).map_err(|e| {
        CliError::new(format!(
            "failed to create skills directory {}: {e}",
            dest_root.display()
        ))
    })?;

    for &skill in &selected {
        let skill_dir = dest_root.join(skill);
        if let Ok(meta) = fs::symlink_metadata(&skill_dir) {
            if meta.file_type().is_symlink() || meta.is_file() {
                fs::remove_file(&skill_dir).map_err(|e| {
                    CliError::new(format!("failed to remove {}: {e}", skill_dir.display()))
                })?;
            } else if meta.is_dir() {
                fs::remove_dir_all(&skill_dir).map_err(|e| {
                    CliError::new(format!("failed to replace {}: {e}", skill_dir.display()))
                })?;
            }
        }

        for file in EMBEDDED_SKILL_FILES.iter().filter(|f| f.skill == skill) {
            let target = skill_dir.join(file.rel_path);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| {
                    CliError::new(format!("failed to create {}: {e}", parent.display()))
                })?;
            }
            fs::write(&target, file.content)
                .map_err(|e| CliError::new(format!("failed to write {}: {e}", target.display())))?;
        }
    }

    if claude_symlink {
        ensure_claude_symlink(dest_root)?;
    }

    Ok(selected.into_iter().map(ToString::to_string).collect())
}

fn ensure_claude_symlink(dest_root: &Path) -> Result<(), CliError> {
    let Some(agents_dir) = dest_root.parent() else {
        return Ok(());
    };
    let Some(project_root) = agents_dir.parent() else {
        return Ok(());
    };
    if agents_dir.file_name().and_then(|s| s.to_str()) != Some(".agents")
        || dest_root.file_name().and_then(|s| s.to_str()) != Some("skills")
    {
        return Ok(());
    }
    let claude_dir = project_root.join(".claude");
    fs::create_dir_all(&claude_dir)
        .map_err(|e| CliError::new(format!("failed to create {}: {e}", claude_dir.display())))?;
    let link_path = claude_dir.join("skills");
    if fs::symlink_metadata(&link_path).is_ok() {
        return Ok(());
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("../.agents/skills", &link_path).map_err(|e| {
            CliError::new(format!(
                "failed to create symlink {}: {e}",
                link_path.display()
            ))
        })?;
    }
    Ok(())
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_skills_include_hub_and_satellites() {
        let names = available_skills();
        for required in [
            "hobel",
            "hobel-mobile",
            "hobel-fluent",
            "hobel-graphics",
            "hobel-performance",
        ] {
            assert!(
                names.contains(&required),
                "missing embedded skill `{required}`; found {names:?}"
            );
        }
    }

    #[test]
    fn install_writes_self_contained_copies_and_claude_symlink() {
        let tmp = std::env::temp_dir().join(format!("hobel-cli-skill-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp).ok();
        let dest = tmp.join(".agents/skills");

        let installed = install_skills(&dest, &[], true).expect("install should succeed");
        assert!(installed.contains(&"hobel".to_string()));
        assert!(dest.join("hobel/SKILL.md").is_file());
        assert!(dest.join("hobel/references/setup-and-cli.md").is_file());
        assert!(dest.join("hobel-mobile/SKILL.md").is_file());
        assert!(!fs::symlink_metadata(dest.join("hobel"))
            .unwrap()
            .file_type()
            .is_symlink());
        #[cfg(unix)]
        {
            let link = tmp.join(".claude/skills");
            assert!(fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink());
            assert!(link.join("hobel/SKILL.md").is_file());
        }

        // Filtering with --only works and rejects unknown names.
        let subset = install_skills(&dest, &["hobel".into(), "hobel-mobile".into()], false)
            .expect("subset install should succeed");
        assert_eq!(
            subset,
            vec!["hobel".to_string(), "hobel-mobile".to_string()]
        );
        assert!(install_skills(&dest, &["hobel-unknown".into()], false).is_err());

        let _ = fs::remove_dir_all(&tmp).ok();
    }
}
