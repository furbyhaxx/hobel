//! Resolves a `wasm-bindgen` CLI compatible with the workspace's `Cargo.lock`.
//!
//! Because `wasm-bindgen-cli` requires its binary schema version to match the `wasm-bindgen`
//! crate in `Cargo.lock`, Hobel checks in order:
//! 1. Explicit `HOBEL_WASM_BINDGEN` override.
//! 2. `wasm-bindgen` on `PATH` when its version matches `Cargo.lock` (or when `Cargo.lock` has no pin).
//! 3. Hobel's version-keyed tool cache (`<cache>/tools/wasm-bindgen-<ver>/bin/wasm-bindgen`).
//! 4. Automatic one-time install of `wasm-bindgen-cli@<ver>` into that version-keyed cache
//!    (trying `cargo binstall` first for fast prebuilt binaries, then `cargo install --locked`),
//!    leaving the user's global `~/.cargo/bin/wasm-bindgen` untouched.
//! 5. Fallback to any `wasm-bindgen` already on `PATH` when offline or auto-install fails,
//!    so compatible newer/custom CLIs are never artificially blocked.

#![allow(clippy::disallowed_methods)]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use toml_edit::DocumentMut;

use crate::CliError;

const BIN_NAME: &str = if cfg!(windows) {
    "wasm-bindgen.exe"
} else {
    "wasm-bindgen"
};

/// Resolves the `wasm-bindgen` executable to run for `workspace_root`.
pub fn resolve(workspace_root: &Path) -> Result<PathBuf, CliError> {
    if let Ok(explicit) = env::var("HOBEL_WASM_BINDGEN")
        && !explicit.trim().is_empty()
    {
        return Ok(PathBuf::from(explicit));
    }

    let expected = locked_wasm_bindgen_version(workspace_root);
    let path_bin = PathBuf::from(BIN_NAME);
    let path_ver = probe_version(&path_bin);

    let Some(expected) = expected else {
        if path_ver.is_some() {
            return Ok(path_bin);
        }
        return Err(CliError::usage(
            "wasm-bindgen CLI not found on PATH; install with `cargo install wasm-bindgen-cli`",
        ));
    };

    if path_ver.as_deref() == Some(expected.as_str()) {
        return Ok(path_bin);
    }

    let tool_root = tool_cache_dir(&expected);
    let cached_bin = tool_root.join("bin").join(BIN_NAME);
    if cached_bin.is_file() && probe_version(&cached_bin).as_deref() == Some(expected.as_str()) {
        return Ok(cached_bin);
    }

    if let Some(found) = &path_ver {
        eprintln!(
            "hobel: PATH has wasm-bindgen {found} while Cargo.lock uses {expected}; caching wasm-bindgen-cli {expected} in {}...",
            tool_root.display()
        );
    } else {
        eprintln!(
            "hobel: caching wasm-bindgen-cli {expected} in {}...",
            tool_root.display()
        );
    }

    if install_cached(&expected, &tool_root).is_ok()
        && cached_bin.is_file()
        && probe_version(&cached_bin).as_deref() == Some(expected.as_str())
    {
        return Ok(cached_bin);
    }

    // If auto-provisioning failed (e.g. offline), let an existing PATH binary try instead of
    // blocking upfront — compatible builds still succeed and incompatible ones explain why.
    if path_ver.is_some() {
        eprintln!(
            "hobel: warning: could not auto-cache wasm-bindgen-cli {expected}; falling back to PATH `wasm-bindgen`"
        );
        return Ok(path_bin);
    }

    Err(CliError::usage(format!(
        "wasm-bindgen-cli {expected} could not be found or auto-installed. Run `cargo install wasm-bindgen-cli --version {expected} --locked` (or `cargo binstall wasm-bindgen-cli@{expected}`)."
    )))
}

/// Parses the locked `wasm-bindgen` crate version from `<workspace_root>/Cargo.lock`, if any.
pub fn locked_wasm_bindgen_version(workspace_root: &Path) -> Option<String> {
    let lock_text = fs::read_to_string(workspace_root.join("Cargo.lock")).ok()?;
    parse_locked_version(&lock_text)
}

fn parse_locked_version(lock_text: &str) -> Option<String> {
    let doc = lock_text.parse::<DocumentMut>().ok()?;
    doc.get("package")?
        .as_array_of_tables()?
        .iter()
        .find_map(|p| {
            let name = p.get("name").and_then(|v| v.as_str())?;
            if name == "wasm-bindgen" {
                p.get("version").and_then(|v| v.as_str()).map(str::to_owned)
            } else {
                None
            }
        })
}

fn probe_version(bin: &Path) -> Option<String> {
    let out = Command::new(bin).arg("--version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_cli_version(&text)
}

fn parse_cli_version(stdout: &str) -> Option<String> {
    let trimmed = stdout.trim();
    trimmed
        .strip_prefix("wasm-bindgen ")
        .map(|rest| rest.split_whitespace().next().unwrap_or(rest).to_owned())
}

fn tool_cache_dir(version: &str) -> PathBuf {
    let base = if let Ok(custom) = env::var("HOBEL_CACHE_DIR")
        && !custom.trim().is_empty()
    {
        PathBuf::from(custom)
    } else if let Ok(preview_cache) = env::var("HOBEL_PREVIEW_CACHE")
        && !preview_cache.trim().is_empty()
    {
        let p = PathBuf::from(preview_cache);
        p.parent().map(Path::to_path_buf).unwrap_or(p)
    } else if let Ok(xdg) = env::var("XDG_CACHE_HOME")
        && !xdg.trim().is_empty()
    {
        PathBuf::from(xdg).join("hobel")
    } else if let Ok(home) = env::var("HOME") {
        PathBuf::from(home).join(".cache").join("hobel")
    } else {
        env::temp_dir().join("hobel-cache")
    };
    base.join("tools").join(format!("wasm-bindgen-{version}"))
}

fn install_cached(version: &str, root: &Path) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|e| e.to_string())?;

    // Fast path: prebuilt binary via cargo-binstall (~2s, no compilation).
    if let Ok(status) = Command::new("cargo")
        .args([
            "binstall",
            "--no-confirm",
            "--version",
            version,
            "--root",
        ])
        .arg(root)
        .arg("wasm-bindgen-cli")
        .status()
        && status.success()
    {
        return Ok(());
    }

    // Fallback: compile from crates.io into the isolated version-keyed root.
    let status = Command::new("cargo")
        .args(["install", "--locked", "--version", version, "--root"])
        .arg(root)
        .arg("wasm-bindgen-cli")
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("cargo install exited with {status}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_locked_and_cli_versions() {
        let lock = r#"
[[package]]
name = "foo"
version = "1.0.0"

[[package]]
name = "wasm-bindgen"
version = "0.2.129"
"#;
        assert_eq!(parse_locked_version(lock).as_deref(), Some("0.2.129"));
        assert_eq!(
            parse_cli_version("wasm-bindgen 0.2.130\n").as_deref(),
            Some("0.2.130")
        );
        assert_eq!(
            parse_cli_version("wasm-bindgen 0.2.129 (abcdef)").as_deref(),
            Some("0.2.129")
        );
        assert_eq!(parse_cli_version("other 1.0"), None);
    }
}
