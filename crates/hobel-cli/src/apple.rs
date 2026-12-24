//! Embedded macOS `.app` and iOS `.app` / `.ipa` packaging drivers.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::CliError;
use crate::build_cmd::CargoEnv;

static IOS_STAGE_SEQ: AtomicU64 = AtomicU64::new(0);

const MAC_BUNDLE_PY: &str = include_str!("../../../scripts/mac_app_bundle.py");
const MAC_INSTALL_PY: &str = include_str!("../../../scripts/mac_app_install.py");
const IOS_APP_SH: &str = include_str!("../../../scripts/ios-app");

const MAC_BOOTSTRAP: &str = r#"
import json, sys, types
bundle_src, install_src = json.load(sys.stdin)
for name, source in [('mac_app_bundle', bundle_src), ('mac_app_install', install_src)]:
    module = sys.modules[name] = types.ModuleType(name)
    exec(compile(source, name + '.py', 'exec'), module.__dict__)
sys.exit(sys.modules['mac_app_install'].main())
"#;

/// Runs the embedded `mac_app_install.py` driver on macOS.
pub fn run_mac_app(args: &[String], cwd: &Path) -> Result<(), CliError> {
    if !cfg!(target_os = "macos") {
        return Err(CliError::new(
            "`hobel build macos` / `hobel install -d macos` requires a macOS host",
        ));
    }
    let mut child = Command::new("python3")
        .args(["-B", "-c", MAC_BOOTSTRAP])
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|err| {
            CliError::new(format!(
                "could not start python3 for macOS packaging: {err}"
            ))
        })?;
    let sent = child.stdin.take().map(|mut stdin| -> io::Result<()> {
        serde_json::to_writer(&mut stdin, &[MAC_BUNDLE_PY, MAC_INSTALL_PY])?;
        stdin.flush()
    });
    let status = child
        .wait()
        .map_err(|err| CliError::new(format!("could not wait for macOS packager: {err}")))?;
    if let Some(Err(err)) = sent {
        return Err(CliError::new(format!(
            "could not send embedded macOS packager to python3: {err}"
        )));
    }
    if status.success() {
        Ok(())
    } else {
        Err(CliError::with_code("", status.code().unwrap_or(1)))
    }
}

/// Runs the embedded `scripts/ios-app` driver on macOS.
pub fn run_ios_app(args: &[String], cwd: &Path, cargo_env: &CargoEnv) -> Result<(), CliError> {
    run_ios_session(args, cwd, cargo_env, None)
}

pub(crate) fn run_ios_session(
    args: &[String],
    cwd: &Path,
    cargo_env: &CargoEnv,
    server: Option<&crate::dev::tokens::TokenServer>,
) -> Result<(), CliError> {
    if !cfg!(target_os = "macos") {
        return Err(CliError::new(
            "iOS builds require a macOS host with Xcode and the iOS SDK installed",
        ));
    }
    let stamp = IOS_STAGE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_script =
        std::env::temp_dir().join(format!("hobel-ios-app-{}-{stamp}.sh", std::process::id()));
    fs::write(&tmp_script, IOS_APP_SH).map_err(|err| {
        CliError::new(format!(
            "failed to stage embedded ios-app script at {}: {err}",
            tmp_script.display()
        ))
    })?;

    let mut cmd = Command::new("bash");
    cmd.env_remove("HOBEL_SIM_ADDR")
        .env_remove("HOBEL_SIM_SECRET");
    cargo_env.apply(&mut cmd);
    if let Some(server) = server {
        cmd.env("HOBEL_SIM_ADDR", server.addr.to_string())
            .env("HOBEL_SIM_SECRET", &server.secret);
    }
    let status = cmd.arg(&tmp_script).args(args).current_dir(cwd).status();
    fs::remove_file(&tmp_script).ok();

    let status = status.map_err(|err| CliError::new(format!("failed to run ios-app: {err}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(CliError::with_code("", status.code().unwrap_or(1)))
    }
}
