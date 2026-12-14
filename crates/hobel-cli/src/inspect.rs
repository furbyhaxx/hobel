//! Local inspector client.

use crate::CliError;
use crate::args::{InspectArgs, InspectQuery, InspectToken};
use crate::inspect_tunnel::{Connection, Target};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::FileTypeExt;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(unix)]
use std::path::PathBuf;
use std::time::Duration;

pub(crate) fn run(args: &InspectArgs) -> Result<(), CliError> {
    let result = match Target::resolve(args)? {
        #[cfg(unix)]
        Target::Unix(socket) => {
            let discovered;
            let socket = if let Some(path) = socket {
                path
            } else {
                discovered = discover()?;
                &discovered
            };
            let stream = UnixStream::connect(socket)
                .map_err(|e| CliError::new(format!("{}: {e}", socket.display())))?;
            stream
                .set_read_timeout(Some(IO_TIMEOUT))
                .map_err(io_error)?;
            stream
                .set_write_timeout(Some(IO_TIMEOUT))
                .map_err(io_error)?;
            session(args, &mut &stream, &mut BufReader::new(&stream))?
        }
        Target::Tcp(port) => tcp_session(args, port, None)?,
        Target::Mobile { port, device } => tcp_session(args, port, Some(device))?,
    };
    write_result(std::io::stdout().lock(), &result)
}

const IO_TIMEOUT: Duration = Duration::from_secs(5);

fn io_error(error: std::io::Error) -> CliError {
    CliError::new(error.to_string())
}

fn tcp_session(
    args: &InspectArgs,
    port: std::num::NonZeroU16,
    device: Option<&str>,
) -> Result<Value, CliError> {
    let from_env;
    let token = if let Some(token) = &args.token {
        token
    } else {
        let value = std::env::var("HOBEL_INSPECT_TOKEN").map_err(|_| {
            CliError::usage("provide the inspector token via HOBEL_INSPECT_TOKEN or --token")
        })?;
        from_env = InspectToken::new(value)?;
        &from_env
    };
    let connection = Connection::connect(port, device)?;
    let stream = &connection.stream;
    stream
        .set_read_timeout(Some(IO_TIMEOUT))
        .map_err(io_error)?;
    stream
        .set_write_timeout(Some(IO_TIMEOUT))
        .map_err(io_error)?;
    let mut writer = stream;
    authenticate(&mut writer, token)?;
    session(args, &mut writer, &mut BufReader::new(stream))
}

fn write_result(mut output: impl Write, result: &Value) -> Result<(), CliError> {
    let mut bytes = serde_json::to_vec(result).map_err(|e| CliError::new(e.to_string()))?;
    bytes.push(b'\n');
    match output.write_all(&bytes) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(CliError::new(format!("stdout: {e}"))),
    }
}

fn authenticate(stream: &mut impl Write, token: &InspectToken) -> Result<(), CliError> {
    stream
        .write_all(token.as_str().as_bytes())
        .and_then(|()| stream.write_all(b"\n"))
        .map_err(|e| CliError::new(e.to_string()))
}

fn session<W: Write, R: BufRead>(
    args: &InspectArgs,
    stream: &mut W,
    reader: &mut R,
) -> Result<Value, CliError> {
    let mut ack = None;
    for (kind, key) in [("Highlight", &args.highlight), ("Hover", &args.hover)] {
        if let Some(key) = key {
            ack = Some(request(
                stream,
                reader,
                json!({"version": 1, "type": kind, "key": key}),
                "Ack",
            )?);
        }
    }
    if let Some(scale) = &args.motion_scale {
        let scale: f32 = scale
            .parse()
            .map_err(|_| CliError::usage("invalid --motion-scale"))?;
        ack = Some(request(
            stream,
            reader,
            json!({"version": 1, "type": "SetMotionScale", "scale": scale}),
            "Ack",
        )?);
    }
    if let InspectQuery::Record(max_frames) = args.query {
        request(
            stream,
            reader,
            json!({"version": 1, "type": "RecordFrames", "enabled": true, "max_frames": max_frames}),
            "Ack",
        )?;
    }
    let held = ack.is_some() || matches!(args.query, InspectQuery::Record(_));
    if held {
        std::thread::sleep(Duration::from_millis(args.duration_ms));
    }
    match &args.query {
        InspectQuery::Snapshot => request(
            stream,
            reader,
            json!({"version": 1, "type": "Snapshot"}),
            "TreeSnapshot",
        ),
        InspectQuery::Pick { x, y } => {
            let x: f32 = x
                .parse()
                .map_err(|_| CliError::usage("invalid --pick coordinate"))?;
            let y: f32 = y
                .parse()
                .map_err(|_| CliError::usage("invalid --pick coordinate"))?;
            request(
                stream,
                reader,
                json!({"version": 1, "type": "PickAt", "x": x, "y": y}),
                "PickedNode",
            )
        }
        InspectQuery::Record(max_frames) => {
            request(
                stream,
                reader,
                json!({"version": 1, "type": "RecordFrames", "enabled": false, "max_frames": max_frames}),
                "Ack",
            )?;
            frames(stream, reader)
        }
        InspectQuery::Frames => frames(stream, reader),
        InspectQuery::Controls => {
            ack.ok_or_else(|| CliError::new("no inspector controls requested"))
        }
    }
}

fn frames<W: Write, R: BufRead>(stream: &mut W, reader: &mut R) -> Result<Value, CliError> {
    let mut frames = Vec::new();
    for index in 0..=240 {
        let response = exchange(
            stream,
            reader,
            json!({"version": 1, "type": "GetFrame", "index": index}),
        )?;
        match response.get("type").and_then(Value::as_str) {
            Some("FrameRecord") if index == 240 => {
                return Err(CliError::new("inspector returned more than 240 frames"));
            }
            Some("FrameRecord") => frames.push(
                response
                    .get("frame")
                    .ok_or_else(|| CliError::new("inspector returned a frame without data"))?
                    .clone(),
            ),
            Some("Error")
                if response.get("message").and_then(Value::as_str)
                    == Some("frame index out of range") =>
            {
                break;
            }
            Some("Error") => return Err(server_error(&response)),
            _ => {
                return Err(CliError::new(
                    "inspector returned an unexpected frame response",
                ));
            }
        }
    }
    Ok(Value::Array(frames))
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

fn request<W: Write, R: BufRead>(
    stream: &mut W,
    reader: &mut R,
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
    let field = match expected {
        "TreeSnapshot" => Some("tree"),
        "PickedNode" => Some("node"),
        _ => None,
    };
    if let Some(field) = field
        && response.get(field).is_none()
    {
        return Err(CliError::new(format!(
            "inspector response is missing {field}"
        )));
    }
    Ok(response)
}

fn exchange<W: Write, R: BufRead>(
    stream: &mut W,
    reader: &mut R,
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

fn server_error(response: &Value) -> CliError {
    match response.get("message").and_then(Value::as_str) {
        Some(message) => CliError::new(format!("inspector: {message}")),
        None => CliError::new("inspector returned an invalid error"),
    }
}

#[cfg(all(test, unix))]
#[path = "inspect_tests.rs"]
mod tests;
