//! The main thread owns only the view. A single worker owns the authenticated
//! connection and any USB forwarding guard for the entire window lifetime.
#[cfg(test)]
mod tests;
mod view;

use super::{CliError, Client, InspectArgs, base64, connect};
use hobel::{App, AppSpec, Pixels, Tx};
use serde_json::{Value, json};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::time::Duration;

pub(super) fn open(args: InspectArgs) -> Result<(), CliError> {
    let (send, rx) = mpsc::sync_channel(16);
    let app = App::new(AppSpec::new(
        "Hobel Inspector",
        (1240., 800.),
        || unreachable!(),
        view::workspace,
    ));
    let handle = app.handle();
    let mut start = Some((args, rx, handle));
    let worker = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = worker.clone();
    let result = app
        .args([])
        .init(move || State::new(send))
        .on_ready(move |_| {
            let Some((args, rx, handle)) = start.take() else {
                return;
            };
            *slot.borrow_mut() = Some(std::thread::spawn(move || {
                let result = connect(&args, |client| {
                    loop {
                        let command = match rx.recv_timeout(Duration::from_secs(30)) {
                            Ok(cmd) => cmd,
                            Err(RecvTimeoutError::Disconnected) => return Ok(()),
                            Err(RecvTimeoutError::Timeout) => {
                                // The server expires inactive sockets at 60s. Status never renders.
                                client.request(json!({"version":1,"type":"Status"}), "Status")?;
                                continue;
                            }
                        };
                        let result = execute(client, command);
                        handle.update(move |s, tx| {
                            tx.instant();
                            s.receive(result, tx)
                        });
                        if !client.connected {
                            return Ok(());
                        }
                    }
                });
                if let Err(e) = result {
                    handle.update(move |s, _| s.message = e.message);
                }
            }));
        })
        .try_run();
    // Dropping the window disconnects the command channel. Let the worker
    // close its socket and remove mobile forwards before the CLI exits.
    if let Some(thread) = worker.take() {
        thread
            .join()
            .map_err(|_| CliError::new("Inspector worker failed"))?;
    }
    result.map_err(CliError::new)
}

#[derive(Clone, Copy, Default)]
struct Flash {
    layout: bool,
    repaint: bool,
}
enum Command {
    Capture,
    Pick(f32, f32),
    Select(String),
    Record(bool),
    Scale(u8),
    Flash(Flash),
    Fill(Option<(String, String)>),
}
struct Capture {
    tree: Value,
    pixels: Pixels,
    scale: f32,
}
enum Reply {
    Captured(Capture),
    Selected(String),
    Recording,
    Frames(Vec<Value>),
    Scale(u8),
    Flash(Flash),
    Fill(Option<(String, String)>),
}

fn execute(client: &mut Client<'_>, command: Command) -> Result<Reply, CliError> {
    Ok(match command {
        Command::Capture => {
            let v = client.request(json!({"version":1,"type":"Screenshot"}), "Screenshot")?;
            let tree = client.snapshot()?["tree"].take();
            let scale = v["scale"]
                .as_f64()
                .map(|n| n as f32)
                .filter(|n| n.is_finite() && *n > 0.)
                .ok_or_else(|| CliError::new("Invalid screenshot scale"))?;
            let data = base64::decode(v["png_base64"].as_str().unwrap_or_default())?;
            let mut reader = image::ImageReader::with_format(
                std::io::Cursor::new(data),
                image::ImageFormat::Png,
            );
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(8192);
            limits.max_image_height = Some(8192);
            limits.max_alloc = Some(128 << 20);
            reader.limits(limits);
            let img = reader
                .decode()
                .map_err(|_| CliError::new("Invalid or oversized screenshot"))?
                .into_rgba8();
            let pixels = Pixels::from_rgba(img.width(), img.height(), img.into_raw());
            Reply::Captured(Capture {
                tree,
                pixels,
                scale,
            })
        }
        Command::Pick(x, y) => {
            let response = client.request(
                json!({"version":1,"type":"PickAt","x":x,"y":y}),
                "PickedNode",
            )?;
            let path = response["node"]["path"]
                .as_str()
                .ok_or_else(|| CliError::new("No element at this point"))?;
            client.key_control("Highlight", Some(path))?;
            Reply::Selected(path.to_owned())
        }
        Command::Select(path) => {
            client.key_control("Highlight", Some(&path))?;
            Reply::Selected(path)
        }
        Command::Scale(scale) => {
            client.motion_scale(f64::from(scale) / 10.)?;
            Reply::Scale(scale)
        }
        Command::Record(enabled) => {
            client.record(enabled, 240)?;
            if enabled {
                Reply::Recording
            } else {
                Reply::Frames(match client.frames()? {
                    Value::Array(frames) => frames,
                    _ => unreachable!(),
                })
            }
        }
        Command::Flash(f) => {
            client.request(
                json!({"version":1,"type":"Flash","layout":f.layout,"repaint":f.repaint}),
                "Ack",
            )?;
            Reply::Flash(f)
        }
        Command::Fill(edit) => {
            let request = match &edit {
                Some((path, fill)) => {
                    json!({"version":1,"type":"PreviewFill","path":path,"fill":fill})
                }
                None => json!({"version":1,"type":"PreviewFill","fill":null}),
            };
            client.request(request, "Ack")?;
            Reply::Fill(edit)
        }
    })
}

enum Timeline {
    Recording,
    Stopped { frames: Vec<Value>, index: usize },
}
struct State {
    send: SyncSender<Command>,
    capture: Option<Capture>,
    selected: usize,
    tab: usize,
    timeline: Timeline,
    zoom: usize,
    flash: Flash,
    scale: u8,
    custom_fill: hobel::TextEdit,
    edit: Option<(String, String)>,
    message: String,
}

impl State {
    fn new(send: SyncSender<Command>) -> Self {
        send.try_send(Command::Capture).ok();
        Self {
            send,
            capture: None,
            selected: 0,
            tab: 0,
            timeline: Timeline::Stopped {
                frames: vec![],
                index: 0,
            },
            zoom: 1,
            flash: Flash::default(),
            scale: 10,
            custom_fill: hobel::TextEdit::new("#"),
            edit: None,
            message: "Connecting…".into(),
        }
    }
    fn request(&mut self, command: Command) {
        self.message = match self.send.try_send(command) {
            Ok(()) => "Working…",
            Err(mpsc::TrySendError::Full(_)) => "Busy, try again",
            Err(mpsc::TrySendError::Disconnected(_)) => "Disconnected",
        }
        .into();
    }
    fn rows(&self) -> &[Value] {
        self.capture
            .as_ref()
            .and_then(|c| c.tree["elements"].as_array())
            .map_or(&[], Vec::as_slice)
    }
    fn receive(&mut self, result: Result<Reply, CliError>, tx: &mut Tx) {
        self.message.clear();
        match result {
            Err(e) => self.message = e.message,
            Ok(Reply::Captured(c)) => {
                let path = self.rows().get(self.selected).map(|v| v["path"].clone());
                self.capture = Some(c);
                self.selected = self
                    .rows()
                    .iter()
                    .position(|v| Some(&v["path"]) == path.as_ref())
                    .unwrap_or_default();
            }
            Ok(Reply::Selected(path)) => {
                if let Some(i) = self.rows().iter().position(|v| v["path"] == path) {
                    self.selected = i;
                    tx.scroll_into_view(format!("element-{i}"));
                } else {
                    self.message = "Tree changed. Capture again.".into()
                }
            }
            Ok(Reply::Recording) => self.timeline = Timeline::Recording,
            Ok(Reply::Frames(frames)) => {
                if frames.is_empty() {
                    self.message = "No frames submitted during recording".into()
                }
                self.timeline = Timeline::Stopped { frames, index: 0 };
            }
            Ok(Reply::Scale(scale)) => self.scale = scale,
            Ok(Reply::Flash(f)) => self.flash = f,
            Ok(Reply::Fill(edit)) => self.edit = edit,
        }
    }
}
