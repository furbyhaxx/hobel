//! Validate fallback Rust edits while the last good debug app is still running.
use std::io::{self, BufRead, BufReader, Read};
use std::process::{Command, Stdio};

use crate::build_cmd::apply_define_envs;
use crate::config::ResolvedRunConfig;
use crate::dev::restart::build_cargo_run_args;

pub(super) fn check(cfg: &ResolvedRunConfig, hot: bool) -> io::Result<Option<String>> {
    let mut args = build_cargo_run_args(cfg);
    if let Some(end) = args.iter().position(|arg| arg == "--") {
        args.truncate(end);
    }
    let mut cmd = Command::new("cargo");
    cmd.current_dir(&cfg.meta.crate_dir)
        .args([
            "check",
            "--quiet",
            "--color",
            "never",
            "--message-format=short",
        ])
        .args(&args[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if hot {
        cmd.args(["--features", "hot"]);
    }
    if let Some(target) = &cfg.target_dir {
        cmd.env("CARGO_TARGET_DIR", target);
    }
    apply_define_envs(&mut cmd, &cfg.app.defines);
    let mut child = cmd.spawn()?;
    let result = child
        .stderr
        .take()
        .map(|reader| first_error(BufReader::new(reader)))
        .transpose();
    let status = child.wait()?;
    if status.success() {
        return Ok(None);
    }
    Ok(Some(result?.flatten().unwrap_or_else(|| {
        "Cargo check failed. Fix the edit to resume live reload.".into()
    })))
}

// Drain the entire pipe even after finding the first message. Keep terminal controls,
// build logs and absolute local source paths out of the on-screen error.
fn first_error(mut reader: impl BufRead) -> io::Result<Option<String>> {
    let mut error = None;
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.by_ref().take(8192).read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if error.is_some() {
            continue;
        }
        let text = String::from_utf8_lossy(&line);
        if let Some(index) = text.find("error[").or_else(|| text.find("error: ")) {
            error = Some(
                text[index..]
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(240)
                    .collect(),
            );
        }
    }
    Ok(error)
}
