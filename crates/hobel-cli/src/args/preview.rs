//! Parser for `hobel preview [path] [options]`.

use std::path::PathBuf;

use super::{Command, PreviewArgs};
use crate::CliError;

pub(super) fn parse(args: &[String]) -> Result<Command, CliError> {
    let mut out = PreviewArgs::default();
    let mut i = 0;

    while i < args.len() {
        let arg = &args[i];
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with('-') => (f, Some(v)),
            _ => (arg.as_str(), None),
        };

        let next_val = |i: &mut usize, name: &str| -> Result<String, CliError> {
            if let Some(v) = inline {
                return Ok(v.to_string());
            }
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| CliError::usage(format!("{name} requires a value")))
        };

        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("preview".to_string()))),
            "--entry" => out.entry = Some(next_val(&mut i, "--entry")?),
            "--snapshot" => out.snapshot = Some(next_val(&mut i, flag)?.into()),
            "--size" => out.sizes.push(next_val(&mut i, flag)?),
            "--tree" => out.tree = true,
            "--state" => out.state = Some(next_val(&mut i, flag)?),
            "--host" => out.host = next_val(&mut i, "--host")?,
            "-p" | "--port" => {
                let raw = next_val(&mut i, "--port")?;
                out.port = raw
                    .parse::<u16>()
                    .map_err(|_| CliError::usage(format!("invalid --port value '{raw}'")))?;
            }
            "--theme" => out.theme = next_val(&mut i, "--theme")?,
            "--dark" => out.dark = Some(true),
            "--light" => out.dark = Some(false),
            "--viewport" => {
                let raw = next_val(&mut i, "--viewport")?;
                match raw.to_ascii_lowercase().as_str() {
                    "desktop" | "phone" | "split" => out.viewport = raw.to_ascii_lowercase(),
                    _ => {
                        return Err(CliError::usage(format!(
                            "invalid --viewport '{raw}'; expected desktop, phone, or split"
                        )));
                    }
                }
            }
            "--frameless" => out.frameless = true,
            "--title" => out.title = Some(next_val(&mut i, "--title")?),
            "--answers" => out.answers = Some(PathBuf::from(next_val(&mut i, "--answers")?)),
            "--widgets" => out
                .widgets
                .push(PathBuf::from(next_val(&mut i, "--widgets")?)),
            "--player" => out.player = Some(next_val(&mut i, "--player")?),
            "--player-manifest" => {
                out.player_manifest = Some(PathBuf::from(next_val(&mut i, "--player-manifest")?));
            }
            "--player-dir" => {
                out.player_dir = Some(PathBuf::from(next_val(&mut i, "--player-dir")?));
            }
            "--desktop" => out.desktop = true,
            "--open" => out.open = true,
            "--catalog" => out.catalog = true,
            "--rebuild-player" => out.rebuild_player = true,
            "--no-watch" => out.watch = false,
            "--bundles-only" => out.bundles_only = true,
            "--json" => out.json = true,
            "--emit-bundle" => {
                out.emit_bundle = Some(PathBuf::from(next_val(&mut i, "--emit-bundle")?));
            }
            other if other.starts_with('-') => {
                return Err(CliError::usage(format!(
                    "unknown flag '{other}' for `hobel preview`. Run `hobel preview --help`."
                )));
            }
            positional => {
                if out.path.is_some() {
                    return Err(CliError::usage(format!(
                        "unexpected extra path '{positional}' for `hobel preview`"
                    )));
                }
                out.path = Some(PathBuf::from(positional));
            }
        }
        i += 1;
    }

    if out.snapshot.is_some() {
        if out.desktop
            || out.catalog
            || out.open
            || out.emit_bundle.is_some()
            || out.bundles_only
            || out.player.is_some()
            || out.player_dir.is_some()
            || out.player_manifest.is_some()
            || out.rebuild_player
        {
            return Err(CliError::usage(
                "--snapshot cannot be combined with player, server or bundle output modes",
            ));
        }
        return Ok(Command::Preview(out));
    }
    if !out.sizes.is_empty() || out.state.is_some() || out.tree {
        return Err(CliError::usage(
            "--size, --state and --tree require --snapshot",
        ));
    }
    if out.emit_bundle.is_some() && out.watch {
        return Err(CliError::usage("--emit-bundle requires --no-watch"));
    }
    out.bundles_only |= out.json || out.emit_bundle.is_some();
    if out.bundles_only && (out.desktop || out.catalog || out.open) {
        return Err(CliError::usage(
            "bundle output cannot be combined with --desktop, --catalog or --open",
        ));
    }
    Ok(Command::Preview(out))
}
