//! Headless and live screenshot options.

use std::path::PathBuf;

use super::parse::{split_flag, value_or_next};
use super::{Command, ScreenshotArgs};
use crate::CliError;

pub(super) fn parse_screenshot(args: &[String]) -> Result<Command, CliError> {
    let mut opts = ScreenshotArgs {
        manifest_path: None,
        package: None,
        bin: None,
        example: None,
        features: Vec::new(),
        no_default_features: false,
        release: false,
        out: None,
        scene: None,
        size: None,
        tree: false,
        script: None,
        app_args: Vec::new(),
        live: None,
    };
    let mut i = 0;
    let mut target = super::inspect::Endpoint::default();
    while i < args.len() {
        let raw = args[i].as_str();
        if raw == "--" {
            opts.app_args.extend(args[i + 1..].iter().cloned());
            break;
        }
        let (flag, inline) = split_flag(raw);
        match flag {
            "--socket" | "--device" | "-d" | "--port" | "--token" => {
                let value = value_or_next(args, &mut i, flag, inline)?;
                target.set(flag, value)?;
            }
            "-h" | "--help" => return Ok(Command::Help(Some("screenshot".to_string()))),
            "--manifest-path" => {
                opts.manifest_path = Some(PathBuf::from(value_or_next(
                    args,
                    &mut i,
                    "--manifest-path",
                    inline,
                )?));
            }
            "-p" | "--package" => {
                opts.package = Some(value_or_next(args, &mut i, flag, inline)?.to_string());
            }
            "--bin" => {
                opts.bin = Some(value_or_next(args, &mut i, "--bin", inline)?.to_string());
            }
            "--example" => {
                opts.example = Some(value_or_next(args, &mut i, "--example", inline)?.to_string());
            }
            "-F" | "--features" => {
                let v = value_or_next(args, &mut i, flag, inline)?;
                for feat in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    opts.features.push(feat.to_string());
                }
            }
            "--no-default-features" => opts.no_default_features = true,
            "--release" => opts.release = true,
            "-o" | "--out" => {
                opts.out = Some(PathBuf::from(value_or_next(args, &mut i, flag, inline)?));
            }
            "--scene" => {
                opts.scene = Some(value_or_next(args, &mut i, "--scene", inline)?.to_string());
            }
            "--size" => {
                let v = value_or_next(args, &mut i, "--size", inline)?;
                let Some((ws, hs)) = v.split_once('x').or_else(|| v.split_once('X')) else {
                    return Err(CliError::usage(format!(
                        "invalid --size '{v}'; expected WxH (e.g. 1280x800)"
                    )));
                };
                let w = ws
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| CliError::usage(format!("invalid width in --size '{v}'")))?;
                let h =
                    hs.parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(|| {
                        CliError::usage(format!("invalid height in --size '{v}'"))
                    })?;
                opts.size = Some((w, h));
            }
            "--tree" => opts.tree = true,
            "--script" => {
                opts.script = Some(PathBuf::from(value_or_next(
                    args, &mut i, "--script", inline,
                )?));
            }
            other => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel screenshot`: {other}"
                )));
            }
        }
        i += 1;
    }
    if target.is_live()? {
        if opts.manifest_path.is_some()
            || opts.package.is_some()
            || opts.bin.is_some()
            || opts.example.is_some()
            || !opts.features.is_empty()
            || opts.no_default_features
            || opts.release
            || opts.scene.is_some()
            || opts.size.is_some()
            || opts.tree
            || opts.script.is_some()
            || !opts.app_args.is_empty()
        {
            return Err(CliError::usage(
                "live screenshot does not accept headless or Cargo options",
            ));
        }
        let mut inspect = target.into_args();
        inspect.screenshot = Some(opts.out.clone().unwrap_or_else(|| "screenshot.png".into()));
        opts.live = Some(Box::new(inspect));
    } else if target.token.is_some() {
        return Err(CliError::usage("--token needs --socket or --device"));
    }
    Ok(Command::Screenshot(opts))
}
