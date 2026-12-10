//! AAudio input, metering, and recording files on a dedicated worker.

use super::{MicPermission, Options, Recorder, Shared, android_file::Writer, meter::Meter};
use crate::SampleFormat;
use crate::aaudio::{Config, Stream};
use hobel_core::machine::Attempt;
use hobel_core::time;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, OnceLock, Weak};
use std::thread::{self, ThreadId};
use std::time::Duration;

pub type PermissionReply = Box<dyn FnOnce(i32) + Send>;
struct PermissionHost { query: fn() -> i32, request: fn(PermissionReply) }
static HOST: OnceLock<PermissionHost> = OnceLock::new();

/// Registers the Android Activity callbacks for checking and requesting microphone permission.
/// Codes are 0 (granted), 1 (denied), 2 (not determined) and 3 (restricted).
pub fn set_android_mic_permission(query: fn() -> i32, request: fn(PermissionReply)) {
    let _ = HOST.set(PermissionHost { query, request });
}

fn permission_code(answer: i32) -> MicPermission {
    match answer {
        0 => MicPermission::Granted,
        1 => MicPermission::Denied,
        2 => MicPermission::Undetermined,
        _ => MicPermission::Restricted,
    }
}

pub(super) fn permission() -> MicPermission {
    HOST.get().map_or(MicPermission::Restricted, |host| permission_code((host.query)()))
}

pub(super) fn request_permission(reply: Box<dyn FnOnce(MicPermission) + Send>) {
    match (HOST.get(), permission()) {
        (Some(host), MicPermission::Undetermined) => (host.request)(Box::new(move |answer| reply(permission_code(answer)))),
        (_, answer) => reply(answer),
    }
}

pub(super) fn preflight() -> Result<(), String> {
    HOST.get().map(|_| ()).ok_or_else(|| "the Android host has no runtime permission bridge".into())
}

const REPLY_PATIENCE: Duration = Duration::from_secs(5);

pub(crate) struct Session { commands: Sender<Command>, worker: ThreadId }

enum Command {
    Pause,
    Resume,
    Stop(Sender<Result<f64, String>>),
    Cancel(Sender<()>),
}

enum Input { Recording(Stream), Paused }

pub(super) fn start(shared: &Arc<Shared>, attempt: Attempt, path: &Path, opts: &Options) -> Result<Session, String> {
    let (commands, receiver) = mpsc::channel();
    let weak = Arc::downgrade(shared);
    let path = path.to_path_buf();
    let opts = opts.clone();
    let worker = thread::Builder::new().name("hobel-android-recorder".into())
        .spawn(move || run(weak, attempt, path, opts, receiver))
        .map_err(|e| format!("could not start the recorder worker: {e}"))?.thread().id();
    Ok(Session { commands, worker })
}

pub(super) fn pause(session: &Session) { session.commands.send(Command::Pause).ok(); }
pub(super) fn resume(session: &Session) { session.commands.send(Command::Resume).ok(); }

pub(super) fn stop(session: Session) -> Result<f64, String> {
    let (reply, done) = mpsc::channel();
    session.commands.send(Command::Stop(reply)).map_err(|_| "the recording already ended")?;
    done.recv_timeout(REPLY_PATIENCE).map_err(|_| "the recorder did not stop")?
}

pub(super) fn finish(session: Session) {
    if session.worker != thread::current().id() { stop(session).ok(); }
}

pub(super) fn cancel(session: Session) {
    let (reply, done) = mpsc::channel();
    if session.commands.send(Command::Cancel(reply)).is_ok() && session.worker != thread::current().id() {
        done.recv_timeout(REPLY_PATIENCE).ok();
    }
}

fn open(config: Config) -> Result<Stream, String> {
    let mut stream = Stream::input(config).map_err(|e| format!("could not open the microphone: {e}"))?;
    stream.start().map_err(|e| format!("could not start the microphone: {e}"))?;
    Ok(stream)
}

fn run(weak: Weak<Shared>, attempt: Attempt, path: PathBuf, opts: Options, commands: Receiver<Command>) {
    let config = Config { format: SampleFormat::I16, rate: opts.sample_rate, channels: opts.channels };
    let (stream, mut writer) = match open(config).and_then(|stream| Writer::open(&path, &opts).map(|writer| (stream, writer))) {
        Ok(opened) => opened,
        Err(error) => {
            if let Some(shared) = weak.upgrade() { shared.failed(attempt, error); }
            return;
        }
    };
    if let Some(shared) = weak.upgrade() { shared.began(attempt); }
    let channels = usize::from(config.channels);
    let mut samples = vec![0i16; (config.rate as usize / 100) * channels];
    let mut captured = 0u64;
    let mut meter = Meter::default();
    let mut last_meter = time::now();
    let mut input = Input::Recording(stream);
    let duration = |frames: u64| frames as f64 / f64::from(config.rate);
    let lost = loop {
        let command = match input {
            Input::Recording(_) => commands.try_recv(),
            Input::Paused => commands.recv().map_err(|_| TryRecvError::Disconnected),
        };
        match command {
            Ok(Command::Pause) => {
                input = Input::Paused;
                meter = Meter::default();
            }
            Ok(Command::Resume) => {
                if matches!(input, Input::Paused) {
                    match open(config) {
                        Ok(stream) => input = Input::Recording(stream),
                        Err(error) => break error,
                    }
                }
            }
            Ok(Command::Stop(reply)) => {
                drop(input);
                reply.send(writer.finish(captured, &opts).map(|()| duration(captured))).ok();
                return;
            }
            Ok(Command::Cancel(reply)) => {
                drop(input);
                drop(writer);
                std::fs::remove_file(&path).ok();
                reply.send(()).ok();
                return;
            }
            Err(TryRecvError::Disconnected) => {
                drop(input);
                writer.finish(captured, &opts).ok();
                return;
            }
            Err(TryRecvError::Empty) => {
                let Input::Recording(stream) = &mut input else { continue };
                let frames = match stream.read_i16(&mut samples) {
                    Ok(0) => continue,
                    Ok(n) => n,
                    Err(e) => break format!("the microphone stopped: {e}"),
                };
                let pcm = &samples[..frames * channels];
                if let Err(error) = writer.write(pcm, captured, &opts) { break error; }
                captured += frames as u64;
                meter.push_samples(pcm.iter().map(|&s| f32::from(s) / 32768.0), config.rate * u32::from(config.channels));
                if last_meter.elapsed() >= Recorder::METER_INTERVAL {
                    last_meter = time::now();
                    if let Some(shared) = weak.upgrade() { shared.metered(attempt, meter.level()); }
                }
            }
        }
    };
    drop(input);
    let finished = writer.finish(captured, &opts);
    if let Some(shared) = weak.upgrade() {
        match finished {
            Ok(()) => shared.interrupted(attempt, lost, duration(captured)),
            Err(error) => shared.failed(attempt, format!("{lost}; {error}")),
        }
    }
}
