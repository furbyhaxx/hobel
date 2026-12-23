//! Runs the embedded Android packager without requiring a Hobel checkout.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::{self, Write};
use std::process::{Command, Stdio};

use crate::CliError;
use crate::build_cmd::apply_define_envs;

const DRIVER: &str = include_str!("../../../scripts/android_app.py");
const CHECKER: &str = include_str!("../../../scripts/check_android_so.py");
const CAPABILITIES: &str = include_str!("../../../scripts/android_capabilities.py");
const ICON: &str = include_str!("../../../scripts/android_icon.py");
pub(crate) const MANIFEST: &str = include_str!("../../../scripts/android-manifest.xml");

const BOOTSTRAP: &str = r#"
import json, sys, types
checker, capabilities, icon, reload_source, driver, template, session = json.load(sys.stdin.buffer)
for name, source in [('check_android_so', checker), ('android_capabilities', capabilities), ('android_icon', icon), ('android_reload', reload_source), ('android_app', driver)]:
    module = sys.modules[name] = types.ModuleType(name)
    exec(compile(source, name + '.py', 'exec'), module.__dict__)
module.RELOAD_SESSION = session
sys.exit(module.main(['hobel', *sys.argv[1:]], template))
"#;

pub(crate) fn invoke(
    mode: &str,
    args: impl IntoIterator<Item = impl AsRef<OsStr>>,
) -> Result<i32, CliError> {
    invoke_with_defines(mode, args, &BTreeMap::new())
}

pub(crate) fn invoke_with_defines(
    mode: &str,
    args: impl IntoIterator<Item = impl AsRef<OsStr>>,
    defines: &BTreeMap<String, String>,
) -> Result<i32, CliError> {
    invoke_with_reload(mode, args, defines, None)
}

pub(crate) fn invoke_with_reload(
    mode: &str,
    args: impl IntoIterator<Item = impl AsRef<OsStr>>,
    defines: &BTreeMap<String, String>,
    server: Option<&crate::dev::tokens::TokenServer>,
) -> Result<i32, CliError> {
    let mut cmd = Command::new("python3");
    cmd.env("PYTHONUTF8", "1");
    cmd.args(["-B", "-c", BOOTSTRAP, mode])
        .args(args)
        .stdin(Stdio::piped());
    apply_define_envs(&mut cmd, defines);
    let mut child = cmd.spawn().map_err(|err| {
        CliError::new(format!(
            "could not start python3 for Android tooling: {err}. Install Python 3.10+ and add it to PATH"
        ))
    })?;
    let sent = child.stdin.take().map(|mut stdin| -> io::Result<()> {
        let reload = include_str!("../../../scripts/android_reload.py");
        let session = server.map(|server| (server.addr.port(), &server.secret));
        serde_json::to_writer(
            &mut stdin,
            &(CHECKER, CAPABILITIES, ICON, reload, DRIVER, MANIFEST, session),
        )?;
        stdin.flush()
    });
    let status = child
        .wait()
        .map_err(|err| CliError::new(format!("could not wait for Android tooling: {err}")))?;
    if let Some(Err(err)) = sent {
        return Err(CliError::new(format!(
            "could not send the embedded Android packager to Python: {err}"
        )));
    }
    Ok(status.code().unwrap_or(130))
}
