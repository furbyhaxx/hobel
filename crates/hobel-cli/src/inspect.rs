//! Local inspector client.

use crate::args::InspectArgs;
#[cfg(unix)]
use crate::args::InspectQuery;
use crate::CliError;

#[cfg(unix)]
use serde_json::{json, Value};
#[cfg(unix)]
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::FileTypeExt;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
pub(crate) fn run(args: &InspectArgs) -> Result<(), CliError> {
    let socket = match &args.socket {
        Some(path) => path.clone(),
        None => discover()?,
    };
    let mut stream = UnixStream::connect(&socket)
        .map_err(|e| CliError::new(format!("{}: {e}", socket.display())))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| CliError::new(e.to_string()))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| CliError::new(e.to_string()))?;
    let reader = stream
        .try_clone()
        .map_err(|e| CliError::new(e.to_string()))?;
    let mut reader = BufReader::new(reader);
    let result = match &args.query {
        InspectQuery::Snapshot => request(
            &mut stream,
            &mut reader,
            json!({"version": 1, "type": "Snapshot"}),
            "TreeSnapshot",
        )?,
        InspectQuery::Pick { x, y } => {
            let x: f32 = x
                .parse()
                .map_err(|_| CliError::usage("invalid --pick coordinate"))?;
            let y: f32 = y
                .parse()
                .map_err(|_| CliError::usage("invalid --pick coordinate"))?;
            request(
                &mut stream,
                &mut reader,
                json!({"version": 1, "type": "PickAt", "x": x, "y": y}),
                "PickedNode",
            )?
        }
        InspectQuery::Frames => {
            let mut frames = Vec::new();
            for index in 0..240 {
                let response = exchange(
                    &mut stream,
                    &mut reader,
                    json!({"version": 1, "type": "GetFrame", "index": index}),
                )?;
                match response.get("type").and_then(Value::as_str) {
                    Some("FrameRecord") => frames.push(
                        response
                            .get("frame")
                            .ok_or_else(|| {
                                CliError::new("inspector returned a frame without data")
                            })?
                            .clone(),
                    ),
                    Some("Error")
                        if response.get("message").and_then(Value::as_str)
                            == Some("frame index out of range") =>
                    {
                        break
                    }
                    Some("Error") => return Err(server_error(&response)),
                    _ => {
                        return Err(CliError::new(
                            "inspector returned an unexpected frame response",
                        ))
                    }
                }
            }
            Value::Array(frames)
        }
    };
    println!(
        "{}",
        serde_json::to_string(&result).map_err(|e| CliError::new(e.to_string()))?
    );
    Ok(())
}

#[cfg(not(unix))]
pub(crate) fn run(_: &InspectArgs) -> Result<(), CliError> {
    Err(CliError::new(
        "inspector connections are not yet supported on this platform",
    ))
}

#[cfg(unix)]
fn discover() -> Result<PathBuf, CliError> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    if !dir.is_absolute() {
        return Err(CliError::new("XDG_RUNTIME_DIR must be an absolute path"));
    }
    let entries =
        std::fs::read_dir(&dir).map_err(|e| CliError::new(format!("{}: {e}", dir.display())))?;
    let mut sockets = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| CliError::new(e.to_string()))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("hobel-inspect-")
            && name.ends_with(".sock")
            && entry
                .file_type()
                .map_err(|e| CliError::new(e.to_string()))?
                .is_socket()
        {
            sockets.push(entry.path());
        }
    }
    match sockets.len() {
        0 => Err(CliError::new(format!(
            "no inspector socket in {}; pass --socket",
            dir.display()
        ))),
        1 => Ok(sockets.remove(0)),
        _ => Err(CliError::new(
            "multiple inspector sockets found; pass --socket",
        )),
    }
}

#[cfg(unix)]
fn request(
    stream: &mut UnixStream,
    reader: &mut BufReader<UnixStream>,
    value: Value,
    expected: &str,
) -> Result<Value, CliError> {
    let response = exchange(stream, reader, value)?;
    if response.get("type").and_then(Value::as_str) == Some("Error") {
        return Err(server_error(&response));
    }
    if response.get("type").and_then(Value::as_str) != Some(expected) {
        return Err(CliError::new("inspector returned an unexpected response"));
    }
    let field = if expected == "TreeSnapshot" {
        "tree"
    } else {
        "node"
    };
    if response.get(field).is_none() {
        return Err(CliError::new(format!(
            "inspector response is missing {field}"
        )));
    }
    Ok(response)
}

#[cfg(unix)]
fn exchange(
    stream: &mut UnixStream,
    reader: &mut BufReader<UnixStream>,
    value: Value,
) -> Result<Value, CliError> {
    serde_json::to_writer(&mut *stream, &value).map_err(|e| CliError::new(e.to_string()))?;
    stream
        .write_all(b"\n")
        .map_err(|e| CliError::new(e.to_string()))?;
    let mut bytes = Vec::new();
    let mut limited = reader.by_ref().take(16 * 1024 * 1024 + 1);
    limited
        .read_until(b'\n', &mut bytes)
        .map_err(|e| CliError::new(e.to_string()))?;
    if !bytes.ends_with(b"\n") || bytes.len() > 16 * 1024 * 1024 {
        return Err(CliError::new(
            "inspector response is incomplete or too large",
        ));
    }
    let response: Value = serde_json::from_slice(&bytes)
        .map_err(|e| CliError::new(format!("invalid inspector response: {e}")))?;
    if response.get("version").and_then(Value::as_u64) != Some(1) {
        return Err(CliError::new("unsupported inspector response version"));
    }
    Ok(response)
}

#[cfg(unix)]
fn server_error(response: &Value) -> CliError {
    match response.get("message").and_then(Value::as_str) {
        Some(message) => CliError::new(format!("inspector: {message}")),
        None => CliError::new("inspector returned an invalid error"),
    }
}

#[cfg(all(test, unix))]
#[path = "inspect_tests.rs"]
mod tests;
