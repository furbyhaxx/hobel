//! Matrix selection and build options for `hobel review`.

use super::parse::{split_flag, value_or_next};
use super::{Command, ReviewArgs};
use crate::CliError;

const DEVICES: &[&str] = &["phone", "tablet", "desktop"];
const THEMES: &[&str] = &["light", "dark"];

fn selection(
    flag: &str,
    raw: &str,
    allowed: &[&'static str],
) -> Result<Vec<&'static str>, CliError> {
    let mut items = Vec::new();
    for item in raw.split(',').map(str::trim) {
        if !allowed.contains(&item) {
            return Err(CliError::usage(format!(
                "invalid {flag} value '{item}'; choose from {}",
                allowed.join(", ")
            )));
        }
        items.push(item);
    }
    Ok(allowed
        .iter()
        .copied()
        .filter(|v| items.contains(v))
        .collect())
}

pub(super) fn parse(args: &[String]) -> Result<Command, CliError> {
    let mut opts = ReviewArgs {
        devices: DEVICES.to_vec(),
        themes: THEMES.to_vec(),
        ..Default::default()
    };
    let mut i = 0;
    while i < args.len() {
        let (flag, inline) = split_flag(&args[i]);
        let mut value = || value_or_next(args, &mut i, flag, inline);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("review".into()))),
            "--manifest-path" => opts.manifest_path = Some(value()?.into()),
            "-p" | "--package" => opts.package = Some(value()?.into()),
            "--bin" => opts.bin = Some(value()?.into()),
            "--example" => opts.example = Some(value()?.into()),
            "--flavor" => opts.flavor = Some(value()?.into()),
            "--exe" => opts.exe = Some(value()?.into()),
            "-o" | "--out" => opts.out = Some(value()?.into()),
            "--strict" if inline.is_none() => opts.strict = true,
            "--json" if inline.is_none() => opts.json = true,
            "--no-default-features" if inline.is_none() => opts.no_default_features = true,
            "--devices" => opts.devices = selection(flag, value()?, DEVICES)?,
            "--themes" => opts.themes = selection(flag, value()?, THEMES)?,
            "--scenes" | "-F" | "--features" => {
                let list = if flag == "--scenes" {
                    &mut opts.scenes
                } else {
                    &mut opts.features
                };
                for item in value()?.split(',').map(str::trim) {
                    if item.is_empty() {
                        return Err(CliError::usage(format!(
                            "{flag} needs a comma-separated list"
                        )));
                    }
                    if !list.iter().any(|name| name == item) {
                        list.push(item.to_owned());
                    }
                }
            }
            _ => {
                return Err(CliError::usage(format!(
                    "unknown argument for `hobel review`: {}",
                    args[i]
                )));
            }
        }
        i += 1;
    }
    if opts.bin.is_some() && opts.example.is_some() {
        return Err(CliError::usage("choose --bin or --example, not both"));
    }
    if opts.exe.is_some()
        && (opts.bin.is_some()
            || opts.example.is_some()
            || opts.flavor.is_some()
            || !opts.features.is_empty()
            || opts.no_default_features)
    {
        return Err(CliError::usage(
            "--exe skips the build; omit target, feature and flavor flags",
        ));
    }
    Ok(Command::Review(opts))
}
