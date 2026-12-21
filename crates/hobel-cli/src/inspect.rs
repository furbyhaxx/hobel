//! Local inspector client.

#[path = "inspect/inspect_actions.rs"]
pub(crate) mod actions;
#[path = "inspect/base64.rs"]
mod base64;
#[path = "inspect/capture.rs"]
pub(crate) mod capture;
#[path = "inspect/inspect_script.rs"]
mod script;
mod ui;

use crate::CliError;
use crate::args::{InspectArgs, InspectQuery, InspectToken};
use crate::inspect_tunnel::{Connection, Target};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::FileTypeExt;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(unix)]
use std::path::PathBuf;
use std::time::Duration;

pub(crate) fn run(args: &InspectArgs) -> Result<(), CliError> {
    if args.query == InspectQuery::Ui {
        Target::resolve(args)?;
        return ui::open(args.clone());
    }
    let result = connect(args, |client| session(args, client))?;
    write_result(std::io::stdout().lock(), &result)
}

fn connect<T>(
    args: &InspectArgs,
    serve: impl FnOnce(&mut Client<'_>) -> Result<T, CliError>,
) -> Result<T, CliError> {
    match Target::resolve(args)? {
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
            serve(&mut Client::new(
                &mut BufWriter::new(&stream),
                &mut BufReader::new(&stream),
            ))
        }
        Target::Tcp(port) => tcp_session(args, port, None, serve),
        Target::Mobile { port, device } => tcp_session(args, port, Some(device), serve),
    }
}

const IO_TIMEOUT: Duration = Duration::from_secs(15);
pub(crate) const DEFAULT_SETTLE_MS: u64 = 5_000;
const DEFAULT_HOLD_MS: u64 = 1_000;
const STATUS_INTERVAL: Duration = Duration::from_millis(30);

fn io_error(error: std::io::Error) -> CliError {
    CliError::new(error.to_string())
}

fn tcp_session<T>(
    args: &InspectArgs,
    port: std::num::NonZeroU16,
    device: Option<&str>,
    serve: impl FnOnce(&mut Client<'_>) -> Result<T, CliError>,
) -> Result<T, CliError> {
    let from_env;
    let token = if let Some(token) = &args.token {
        token
    } else {
        let value = std::env::var_os("HOBEL_INSPECT_TOKEN")
            .and_then(|value| value.into_string().ok())
            .ok_or_else(|| {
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
    stream.set_nodelay(true).map_err(io_error)?;
    let mut writer = BufWriter::new(stream);
    authenticate(&mut writer, token)?;
    serve(&mut Client::new(&mut writer, &mut BufReader::new(stream)))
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
        .and_then(|()| stream.flush())
        .map_err(|e| CliError::new(e.to_string()))
}

impl<'a> Client<'a> {
    fn new(stream: &'a mut dyn Write, reader: &'a mut dyn BufRead) -> Self {
        Self {
            stream,
            reader,
            burst_active: false,
            connected: true,
        }
    }
}

fn session(args: &InspectArgs, client: &mut Client<'_>) -> Result<Value, CliError> {
    let mut fallback = None;
    for (kind, key) in [("Highlight", &args.highlight), ("Hover", &args.hover)] {
        if let Some(key) = key {
            fallback = Some(client.key_control(kind, Some(key))?);
        }
    }
    if let Some(scale) = &args.motion_scale {
        let scale = scale
            .parse()
            .map_err(|_| CliError::usage("invalid --motion-scale"))?;
        fallback = Some(client.motion_scale(scale)?);
    }
    if let InspectQuery::Record(max_frames) = args.query {
        client.record(true, max_frames)?;
    }
    if args.gestures {
        client.request(
            json!({"version":1,"type":"RecordGestures","enabled":true}),
            "Ack",
        )?;
    }

    let mut drive = |client: &mut Client<'_>| {
        for action in &args.actions {
            fallback = Some(match action {
                actions::InlineAction::Input(action) => action.run(client)?,
                actions::InlineAction::Script(path) => script::run(client, path)?,
            });
        }
        args.settle_ms
            .filter(|_| {
                args.burst
                    .as_ref()
                    .is_none_or(|burst| burst.duration_ms == 0)
            })
            .map(|ms| client.settle(ms))
            .transpose()
    };
    let (burst, settled) = if let Some(burst) = &args.burst {
        let (summary, settled) = burst.run(client, drive)?;
        (Some(summary), settled)
    } else {
        (None, drive(client)?)
    };

    if matches!(args.query, InspectQuery::Record(_))
        || (args.gestures && args.burst.is_none())
        || (args.actions.is_empty()
            && args.burst.is_none()
            && args.screenshot.is_none()
            && args.settle_ms.is_none()
            && fallback.is_some())
    {
        std::thread::sleep(Duration::from_millis(
            args.duration_ms.unwrap_or(DEFAULT_HOLD_MS),
        ));
    }

    let gestures = if args.gestures {
        let log = client.request(
            json!({"version":1,"type":"RecordGestures","enabled":false}),
            "GestureLog",
        )?;
        number(&log, "dropped")?;
        if !log["events"].is_array() {
            return Err(CliError::new("inspector returned an invalid gesture log"));
        }
        Some(log)
    } else {
        None
    };
    let screenshot = args
        .screenshot
        .as_deref()
        .map(|out| capture::screenshot(client, out, args.crop))
        .transpose()?;
    let query = match &args.query {
        InspectQuery::Snapshot => Some(client.snapshot()?),
        InspectQuery::Pick { x, y } => {
            let coordinate = |value: &str| {
                value
                    .parse::<f32>()
                    .map_err(|_| CliError::usage("invalid --pick coordinate"))
            };
            Some(client.request(
                json!({"version":1,"type":"PickAt","x":coordinate(x)?,"y":coordinate(y)?}),
                "PickedNode",
            )?)
        }
        InspectQuery::Record(max_frames) => {
            client.record(false, *max_frames)?;
            Some(client.frames()?)
        }
        InspectQuery::Frames => Some(client.frames()?),
        InspectQuery::Query(selector) => Some(client.request(
            json!({"version":1,"type":"Query","selector":selector}),
            "QueryResult",
        )?),
        InspectQuery::Ui => unreachable!("UI owns the connection"),
        InspectQuery::Controls => None,
    };
    let results = [
        ("burst", burst),
        ("gestures", gestures),
        ("screenshot", screenshot),
        ("query", query),
    ];
    if results.iter().filter(|(_, value)| value.is_some()).count() > 1 {
        return Ok(Value::Object(
            results
                .into_iter()
                .filter_map(|(key, value)| Some((key.into(), value?)))
                .collect(),
        ));
    }
    results
        .into_iter()
        .find_map(|(_, value)| value)
        .or(settled)
        .or(fallback)
        .ok_or_else(|| CliError::new("no inspector operation requested"))
}

pub(crate) struct Client<'a> {
    stream: &'a mut dyn Write,
    reader: &'a mut dyn BufRead,
    burst_active: bool,
    connected: bool,
}

impl Client<'_> {
    fn snapshot(&mut self) -> Result<Value, CliError> {
        self.request(json!({"version":1,"type":"Snapshot"}), "TreeSnapshot")
    }

    fn key_control(&mut self, kind: &str, key: Option<&str>) -> Result<Value, CliError> {
        self.request(json!({"version":1,"type":kind,"key":key}), "Ack")
    }

    fn motion_scale(&mut self, scale: f64) -> Result<Value, CliError> {
        self.request(
            json!({"version":1,"type":"SetMotionScale","scale":scale}),
            "Ack",
        )
    }

    fn record(&mut self, enabled: bool, max_frames: usize) -> Result<(), CliError> {
        self.request(
            json!({"version":1,"type":"RecordFrames","enabled":enabled,"max_frames":max_frames}),
            "Ack",
        )?;
        Ok(())
    }

    fn settle(&mut self, timeout_ms: u64) -> Result<Value, CliError> {
        let start = crate::monotonic_now();
        let timeout = Duration::from_millis(timeout_ms);
        loop {
            let status = self.request(json!({"version":1,"type":"Status"}), "Status")?;
            let animating = status["animating"]
                .as_bool()
                .ok_or_else(|| CliError::new("inspector status is missing animating"))?;
            let needs_frame = status["needs_frame"]
                .as_bool()
                .ok_or_else(|| CliError::new("inspector status is missing needs_frame"))?;
            let reasons = status["reasons"]
                .as_array()
                .filter(|items| items.iter().all(Value::is_string))
                .ok_or_else(|| CliError::new("inspector status is missing reasons"))?;
            if !animating && !needs_frame {
                return Ok(status);
            }
            let remaining = timeout.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                return Err(CliError::new(json!({
                    "version":1,"type":"Error","message":"inspector did not settle before timeout",
                    "animating":animating,"needs_frame":needs_frame,"reasons":reasons,
                }).to_string()));
            }
            std::thread::sleep(remaining.min(STATUS_INTERVAL));
        }
    }

    fn frames(&mut self) -> Result<Value, CliError> {
        let mut frames = Vec::new();
        for index in 0..=240 {
            let mut response =
                self.exchange(json!({"version":1,"type":"GetFrame","index":index}))?;
            match response["type"].as_str() {
                Some("FrameRecord") if index == 240 => {
                    return Err(CliError::new("inspector returned more than 240 frames"));
                }
                Some("FrameRecord") => frames.push(
                    response
                        .get_mut("frame")
                        .ok_or_else(|| CliError::new("inspector returned a frame without data"))?
                        .take(),
                ),
                Some("Error") if response["message"] == "frame index out of range" => break,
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

    fn exchange(&mut self, value: Value) -> Result<Value, CliError> {
        if !self.connected {
            return Err(CliError::new("inspector connection is no longer usable"));
        }
        let result = exchange(self.stream, self.reader, value);
        self.connected = result.is_ok();
        result
    }

    fn request(&mut self, value: Value, expected: &str) -> Result<Value, CliError> {
        let response = self.exchange(value)?;
        if response["type"] == "Error" {
            return Err(server_error(&response));
        }
        if response["type"] != expected {
            return Err(CliError::new("inspector returned an unexpected response"));
        }
        let field = match expected {
            "TreeSnapshot" => Some("tree"),
            "PickedNode" => Some("node"),
            "QueryResult" => Some("matches"),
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
}

fn number(response: &Value, field: &str) -> Result<u64, CliError> {
    response[field]
        .as_u64()
        .ok_or_else(|| CliError::new(format!("inspector response is missing a valid {field}")))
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

fn exchange(
    stream: &mut dyn Write,
    reader: &mut dyn BufRead,
    value: Value,
) -> Result<Value, CliError> {
    serde_json::to_writer(&mut *stream, &value)
        .map_err(|_| CliError::new("failed to send inspector request"))?;
    stream
        .write_all(b"\n")
        .and_then(|()| stream.flush())
        .map_err(io_error)?;
    let mut bytes = Vec::new();
    let mut limited = reader.take(16 * 1024 * 1024 + 1);
    limited
        .read_until(b'\n', &mut bytes)
        .map_err(|e| CliError::new(e.to_string()))?;
    if !bytes.ends_with(b"\n") || bytes.len() > 16 * 1024 * 1024 {
        return Err(CliError::new(
            "inspector response is incomplete or too large",
        ));
    }
    let response: Value = serde_json::from_slice(&bytes).map_err(|e| {
        CliError::new(format!(
            "invalid inspector response at line {}, column {}",
            e.line(),
            e.column()
        ))
    })?;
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
