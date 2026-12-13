//! Parser for `hobel skill <list|install> [options]`.

use std::path::PathBuf;

use super::{Command, SkillAction, SkillArgs};
use crate::CliError;

pub(super) fn parse(args: &[String]) -> Result<Command, CliError> {
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(Command::Help(Some("skill".to_string())));
    };
    match first {
        "-h" | "--help" => Ok(Command::Help(Some("skill".to_string()))),
        "list" => {
            if args.len() > 1 {
                if matches!(args[1].as_str(), "-h" | "--help") {
                    return Ok(Command::Help(Some("skill".to_string())));
                }
                return Err(CliError::usage(format!(
                    "unexpected argument for `hobel skill list`: {}",
                    args[1]
                )));
            }
            Ok(Command::Skill(SkillArgs {
                action: SkillAction::List,
            }))
        }
        "install" => parse_install(&args[1..]),
        other => Err(CliError::usage(format!(
            "unknown `hobel skill` subcommand '{other}'; expected `list` or `install`"
        ))),
    }
}

fn parse_install(args: &[String]) -> Result<Command, CliError> {
    let mut dir: Option<PathBuf> = None;
    let mut global = false;
    let mut only: Vec<String> = Vec::new();
    let mut claude_symlink = false;

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let (flag, inline) = match arg.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k, Some(v)),
            _ => (arg.as_str(), None),
        };
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("skill".to_string()))),
            "--global" => global = true,
            "--claude-symlink" => claude_symlink = true,
            "--dir" => {
                let v = match inline {
                    Some(v) => v,
                    None => {
                        i += 1;
                        args.get(i)
                            .map(String::as_str)
                            .ok_or_else(|| CliError::usage("--dir requires a path"))?
                    }
                };
                dir = Some(PathBuf::from(v));
            }
            "--only" => {
                let v = match inline {
                    Some(v) => v,
                    None => {
                        i += 1;
                        args.get(i).map(String::as_str).ok_or_else(|| {
                            CliError::usage("--only requires a skill name or comma list")
                        })?
                    }
                };
                for item in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    only.push(item.to_string());
                }
            }
            other => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel skill install`: {other}"
                )));
            }
        }
        i += 1;
    }

    if dir.is_some() && global {
        return Err(CliError::usage("--dir and --global cannot be combined"));
    }

    Ok(Command::Skill(SkillArgs {
        action: SkillAction::Install {
            dir,
            global,
            only,
            claude_symlink,
        },
    }))
}
