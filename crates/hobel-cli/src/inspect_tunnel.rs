//! Local inspector targets and the lifetime of a mobile port forward.

use std::io;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::num::NonZeroU16;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::CliError;
use crate::args::InspectArgs;
use crate::devices;

const DEFAULT_PORT: NonZeroU16 = NonZeroU16::new(19847).unwrap();
const TOKEN_VAR: &str = "HOBEL_INSPECT_TOKEN";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Target<'a> {
    #[cfg(unix)]
    Unix(Option<&'a Path>),
    Tcp(NonZeroU16),
    Mobile {
        device: &'a str,
        port: NonZeroU16,
    },
}

impl<'a> Target<'a> {
    pub(crate) fn resolve(args: &'a InspectArgs) -> Result<Self, CliError> {
        if let Some(device) = &args.device {
            return Ok(Self::Mobile {
                device,
                port: args.port.unwrap_or(DEFAULT_PORT),
            });
        }
        let socket = args.socket.as_deref();
        if let Some(socket) = socket.and_then(Path::to_str) {
            let port = socket.strip_prefix("127.0.0.1:").or_else(|| {
                (!socket.is_empty() && socket.bytes().all(|b| b.is_ascii_digit())).then_some(socket)
            });
            if let Some(port) = port {
                return port
                    .parse()
                    .map(Self::Tcp)
                    .map_err(|_| CliError::usage("--socket TCP port must be between 1 and 65535"));
            }
        }
        #[cfg(unix)]
        return Ok(Self::Unix(socket));
        #[cfg(not(unix))]
        Err(CliError::usage(
            "pass --socket <loopback port> or --device <id>",
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Device<'a> {
    Android(Option<&'a str>),
    Simulator,
    IosUsb(&'a str),
}

impl<'a> Device<'a> {
    fn explicit(selector: &'a str) -> Result<Option<Self>, CliError> {
        match selector {
            "android" => return Ok(Some(Self::Android(None))),
            "ios-simulator" => return Ok(Some(Self::Simulator)),
            _ => {}
        }
        let Some((kind, id)) = selector.split_once(':') else {
            return Ok(None);
        };
        let device = match kind {
            "android" => Self::Android(Some(id)),
            "ios" => Self::IosUsb(id),
            _ => return Ok(None),
        };
        if id.is_empty() || id.starts_with('-') {
            return Err(CliError::usage(
                "device selector needs a serial or device ID after ':'",
            ));
        }
        Ok(Some(device))
    }

    fn identify(id: &'a str) -> Self {
        if ios_usb_id(id) {
            Self::IosUsb(id)
        } else if cfg!(target_os = "macos") && ios_simulator_id(id) {
            Self::Simulator
        } else {
            Self::Android(Some(id))
        }
    }
}

fn ios_usb_id(id: &str) -> bool {
    let hex = |part: &str| part.bytes().all(|b| b.is_ascii_hexdigit());
    (id.len() == 40 && hex(id))
        || id.split_once('-').is_some_and(|(head, tail)| {
            head.len() == 8 && tail.len() == 16 && hex(head) && hex(tail)
        })
}

fn ios_simulator_id(id: &str) -> bool {
    let mut parts = id.split('-');
    [8, 4, 4, 4, 12].into_iter().all(|len| {
        parts
            .next()
            .is_some_and(|part| part.len() == len && part.bytes().all(|b| b.is_ascii_hexdigit()))
    }) && parts.next().is_none()
}

pub(crate) struct Connection {
    pub(crate) stream: TcpStream,
    _forward: Option<Forward>,
}

impl Connection {
    pub(crate) fn connect(port: NonZeroU16, device: Option<&str>) -> Result<Self, CliError> {
        let mut forward = match device {
            None => None,
            Some(selector) => {
                let device =
                    Device::explicit(selector)?.unwrap_or_else(|| Device::identify(selector));
                match device {
                    Device::Android(serial) => Some(Forward::Adb(AdbForward::start(serial, port)?)),
                    Device::IosUsb(udid) => Some(Forward::Ios(IosForward::start(udid, port)?)),
                    Device::Simulator => None,
                }
            }
        };
        let stream = match &mut forward {
            Some(Forward::Adb(adb)) => connect_loopback(adb.port)?,
            Some(Forward::Ios(ios)) => ios.connect()?,
            None => connect_loopback(port)?,
        };
        Ok(Self {
            stream,
            _forward: forward,
        })
    }
}

fn connect_loopback(port: NonZeroU16) -> Result<TcpStream, CliError> {
    TcpStream::connect((Ipv4Addr::LOCALHOST, port.get()))
        .map_err(|err| CliError::new(format!("127.0.0.1:{port}: {err}")))
}

enum Forward {
    Adb(AdbForward),
    Ios(IosForward),
}

struct AdbForward {
    adb: std::path::PathBuf,
    serial: Option<String>,
    port: NonZeroU16,
}

impl AdbForward {
    fn start(serial: Option<&str>, remote: NonZeroU16) -> Result<Self, CliError> {
        let adb = devices::find_android_tool("platform-tools", "adb").ok_or_else(|| {
            CliError::new("adb not found; install Android platform-tools or set ANDROID_HOME")
        })?;
        Self::open(adb, serial, remote)
    }

    fn open(
        adb: std::path::PathBuf,
        serial: Option<&str>,
        remote: NonZeroU16,
    ) -> Result<Self, CliError> {
        let output = adb_command(&adb, serial)
            .args(["forward", "tcp:0"])
            .arg(format!("tcp:{remote}"))
            .output()
            .map_err(|err| CliError::new(format!("adb forward: {err}")))?;
        if !output.status.success() {
            return Err(CliError::new(format!(
                "adb forward: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(Self {
            adb,
            serial: serial.map(str::to_owned),
            port: adb_port(&output.stdout)?,
        })
    }
}

impl Drop for AdbForward {
    fn drop(&mut self) {
        let result = adb_command(&self.adb, self.serial.as_deref())
            .args(["forward", "--remove"])
            .arg(format!("tcp:{}", self.port))
            .output();
        if !result.is_ok_and(|output| output.status.success()) {
            eprintln!(
                "hobel inspect: could not remove adb forward tcp:{}",
                self.port
            );
        }
    }
}

fn adb_command(adb: &Path, serial: Option<&str>) -> Command {
    let mut command = Command::new(adb);
    if let Some(serial) = serial {
        command.args(["-s", serial]);
    }
    command.env_remove(TOKEN_VAR);
    command
}

fn adb_port(output: &[u8]) -> Result<NonZeroU16, CliError> {
    std::str::from_utf8(output)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .ok_or_else(|| {
            CliError::new(
                "adb forward did not return a valid local port; update Android platform-tools",
            )
        })
}

#[derive(Clone, Copy)]
enum IosProxy {
    Iproxy,
    Pymobiledevice,
}

impl IosProxy {
    fn command(self, udid: &str, local: NonZeroU16, remote: NonZeroU16) -> Command {
        let mut command = match self {
            Self::Iproxy => {
                let mut command = Command::new("iproxy");
                command
                    .args(["--source", "127.0.0.1", "--udid", udid])
                    .arg(format!("{local}:{remote}"));
                command
            }
            Self::Pymobiledevice => {
                let mut command = Command::new("pymobiledevice3");
                command
                    .args(["usbmux", "forward", "--host", "127.0.0.1", "--serial", udid])
                    .args([local.to_string(), remote.to_string()]);
                command
            }
        };
        command
            .env_remove(TOKEN_VAR)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }
}

struct IosForward {
    child: Child,
    port: NonZeroU16,
}

impl IosForward {
    fn start(udid: &str, remote: NonZeroU16) -> Result<Self, CliError> {
        let reserved = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|listener| listener.local_addr())
            .map_err(|err| CliError::new(format!("allocate local iOS tunnel port: {err}")))?;
        let port = NonZeroU16::new(reserved.port()).expect("the OS assigned a port");
        for proxy in [IosProxy::Iproxy, IosProxy::Pymobiledevice] {
            let mut command = proxy.command(udid, port, remote);
            match command.spawn() {
                Ok(child) => return Ok(Self { child, port }),
                Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
                Err(err) => return Err(CliError::new(format!("start iOS USB tunnel: {err}"))),
            }
        }
        Err(CliError::new(
            "iOS USB forwarding requires iproxy (libusbmuxd) or pymobiledevice3 on PATH",
        ))
    }

    fn connect(&mut self) -> Result<TcpStream, CliError> {
        let deadline = crate::monotonic_now() + Duration::from_secs(5);
        loop {
            if let Some(status) = self
                .child
                .try_wait()
                .map_err(|err| CliError::new(err.to_string()))?
            {
                return Err(CliError::new(format!(
                    "iOS USB tunnel exited ({status}); check usbmuxd, the device ID, and the proxy version"
                )));
            }
            match TcpStream::connect((Ipv4Addr::LOCALHOST, self.port.get())) {
                Ok(stream) => return Ok(stream),
                Err(err)
                    if err.kind() == io::ErrorKind::ConnectionRefused
                        && crate::monotonic_now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(err) => {
                    return Err(CliError::new(format!(
                        "iOS USB tunnel at 127.0.0.1:{}: {err}; check usbmuxd and the device ID",
                        self.port
                    )));
                }
            }
        }
    }
}

impl Drop for IosForward {
    fn drop(&mut self) {
        let _ = self.child.kill().ok();
        let _ = self.child.wait().ok();
    }
}

#[cfg(test)]
#[path = "inspect_tunnel_tests.rs"]
mod tests;
