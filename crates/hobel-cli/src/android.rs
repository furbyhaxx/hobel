//! Runs the same Android packager as the repository script, without requiring a checkout.

use std::ffi::OsStr;
use std::io::{self, Write};
use std::process::{Command, Stdio};

use crate::CliError;
use crate::args::AndroidArgs;

const DRIVER: &str = include_str!("../../../scripts/android_app.py");
const CHECKER: &str = include_str!("../../../scripts/check_android_so.py");
pub(crate) const MANIFEST: &str = include_str!("../../../scripts/android-manifest.xml");

const BOOTSTRAP: &str = r#"
import json, sys, types
checker, driver, template = json.load(sys.stdin)
for name, source in [('check_android_so', checker), ('android_app', driver)]:
    module = sys.modules[name] = types.ModuleType(name)
    exec(compile(source, name + '.py', 'exec'), module.__dict__)
sys.exit(module.main(['hobel', *sys.argv[1:]], template))
"#;

pub(crate) fn run(opts: AndroidArgs) -> Result<(), CliError> {
    let code = invoke(opts.action.name(), opts.args)?;
    if code == 0 {
        Ok(())
    } else {
        // argparse and the packager have already reported the error.
        Err(CliError::with_code("", code))
    }
}

pub(crate) fn invoke(mode: &str, args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Result<i32, CliError> {
    let mut child = Command::new("python3")
        .args(["-B", "-c", BOOTSTRAP, mode])
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|err| CliError::new(format!(
            "could not start python3 for Android tooling: {err}. Install Python 3.10+ and add it to PATH"
        )))?;
    let sent = child.stdin.take().map(|mut stdin| -> io::Result<()> {
        serde_json::to_writer(&mut stdin, &[CHECKER, DRIVER, MANIFEST])?;
        stdin.flush()
    });
    let status = child.wait().map_err(|err| CliError::new(format!("could not wait for Android tooling: {err}")))?;
    if let Some(Err(err)) = sent {
        return Err(CliError::new(format!("could not send the embedded Android packager to Python: {err}")));
    }
    Ok(status.code().unwrap_or(130))
}
