//! One debug desktop launch gets one loopback connection and a fresh bearer secret.
//! The CLI owns the file, watcher and socket. The app only receives validated snapshots.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use notify::{RecursiveMode, Watcher};

use crate::CliError;
use crate::config::{ResolvedRunConfig, strip_windows_verbatim};
use crate::monotonic_now;

mod literals;
mod preflight;
mod sources;
use literals::Overrides;
use sources::Sources;

const MAX_BYTES: usize = 65_536;
const TIMEOUT: Duration = Duration::from_millis(500);
const ADDR: &str = "HOBEL_DEV_TOKENS_ADDR";
const SECRET: &str = "HOBEL_DEV_TOKENS_SECRET";

pub(crate) struct TokenServer {
    sources: Sources,
    overrides: Arc<Overrides>,
    pub(crate) addr: SocketAddr,
    pub(crate) secret: String,
    stop: Arc<AtomicBool>,
    wake: mpsc::SyncSender<()>,
    worker: Option<thread::JoinHandle<()>>,
}

impl TokenServer {
    pub(crate) fn for_mobile(cfg: &ResolvedRunConfig) -> Result<Option<Self>, CliError> {
        Self::configured(cfg, !cfg.release, false)
    }

    pub(crate) fn for_run(cfg: &ResolvedRunConfig) -> Result<Option<Self>, CliError> {
        Self::configured(cfg, !cfg.release && cfg.profile.is_none(), true)
    }

    fn configured(
        cfg: &ResolvedRunConfig,
        enabled: bool,
        desktop: bool,
    ) -> Result<Option<Self>, CliError> {
        let run = &cfg.hobel_config.run;
        if run.tokens.is_none() && run.reload_assets.is_empty() && run.literals.is_empty() {
            return Ok(None);
        }
        if !enabled {
            return Ok(None);
        }
        let base = cfg
            .config_source
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(&cfg.meta.crate_dir);
        Sources::new(base, run.tokens.as_deref(), &run.reload_assets)
            .and_then(|mut sources| {
                sources.literals = run.literals.iter().map(|path| base.join(path)).collect();
                if !desktop && !sources.literals.is_empty() {
                    sources.mobile_baseline = Some(sources.literal_snapshot()?);
                }
                Self::start(sources)
            })
            .map(Some)
            .map_err(|err| {
                CliError::new(format!(
                    "cannot start dev reload for {}: {err}",
                    base.display()
                ))
            })
    }

    fn start(sources: Sources) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let addr = listener.local_addr()?;
        listener.set_nonblocking(true)?;
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes)
            .map_err(|_| io::Error::other("cannot generate launch secret"))?;
        let secret = blake3::Hash::from(bytes).to_hex().to_string();
        let (wake, events) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let closed = stop.clone();
        let overrides = Arc::new(Overrides::default());
        let live = overrides.clone();
        let source = sources.clone();
        let signal = wake.clone();
        let expected = format!("{secret}\n");
        let worker = thread::Builder::new()
            .name("hobel-dev-tokens".into())
            .spawn(move || {
                while !closed.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            if authenticate(&mut stream, expected.as_bytes()).is_ok() {
                                drop(listener);
                                if !source.literals.is_empty() {
                                    let mut capability = [0];
                                    if stream.set_read_timeout(Some(TIMEOUT)).is_ok()
                                        && stream.read_exact(&mut capability).is_ok()
                                        && capability == *b"L"
                                    {
                                        live.connected.store(true, Ordering::Release);
                                    }
                                }
                                if let Err(err) =
                                    serve(stream, &source, signal, events, &closed, &live)
                                    && !closed.load(Ordering::Acquire)
                                {
                                    eprintln!("hobel run: token stream ended: {err}");
                                }
                                live.connected.store(false, Ordering::Release);
                                return;
                            }
                        }
                        Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                            events.recv_timeout(Duration::from_millis(20)).ok();
                        }
                        Err(err) => {
                            eprintln!("hobel run: token listener stopped: {err}");
                            return;
                        }
                    }
                }
            })?;
        Ok(Self {
            sources,
            overrides,
            addr,
            secret,
            stop,
            wake,
            worker: Some(worker),
        })
    }

    pub(super) fn excluded_paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.sources.files()
    }

    pub(super) fn exclude(&self, files: &mut Vec<(String, PathBuf)>) {
        files.retain(|(_, path)| !self.excluded_paths().any(|file| file == path));
    }

    pub(super) fn apply_env(&self, cmd: &mut Command) {
        if !self.sources.literals.is_empty() {
            cmd.env("HOBEL_DEV_LITERALS", "1");
        }
        cmd.env(ADDR, self.addr.to_string())
            .env(SECRET, &self.secret);
    }
}

impl Drop for TokenServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.wake.try_send(()).ok();
        if let Some(worker) = self.worker.take() {
            worker.join().ok();
        }
    }
}

fn authenticate(stream: &mut TcpStream, expected: &[u8]) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    let deadline = monotonic_now() + TIMEOUT;
    let mut request = [0; 65];
    let mut remaining = &mut request[..];
    while !remaining.is_empty() {
        let timeout = deadline
            .checked_duration_since(monotonic_now())
            .ok_or(io::ErrorKind::TimedOut)?;
        stream.set_read_timeout(Some(timeout))?;
        let n = stream.read(remaining)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        remaining = &mut remaining[n..];
    }
    if request != expected {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

fn read(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() > limit as u64 {
        return Err(io::Error::other("invalid or oversized reload file"));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != meta.len() || path.metadata()?.modified()? != meta.modified()? {
        return Err(io::Error::other("file changed during read"));
    }
    Ok(bytes)
}

fn snapshot(path: &Path) -> io::Result<Vec<u8>> {
    let bytes = read(path, MAX_BYTES)?;
    let tokens: BTreeMap<String, String> = if path.extension().is_some_and(|ext| ext == "toml") {
        let doc = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|text| text.parse::<toml_edit::DocumentMut>().ok())
            .ok_or_else(|| io::Error::other("invalid token TOML"))?;
        doc.iter()
            .map(|(name, item)| {
                let value = item
                    .as_str()
                    .ok_or_else(|| io::Error::other("expected flat TOML string values"))?;
                Ok::<_, io::Error>((name.to_owned(), value.to_owned()))
            })
            .collect::<io::Result<_>>()?
    } else {
        serde_json::from_slice(&bytes)
            .map_err(|_| io::Error::other("expected a JSON object of string values"))?
    };
    let mut line = serde_json::to_vec(&tokens)?;
    if line.len() > MAX_BYTES {
        return Err(io::Error::other(
            "encoded token snapshot exceeds 65536 bytes",
        ));
    }
    line.push(b'\n');
    Ok(line)
}

fn watch(
    sources: &Sources,
    signal: mpsc::SyncSender<()>,
) -> notify::Result<notify::RecommendedWatcher> {
    let targets: Vec<_> = sources.watched().cloned().collect();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if let Ok(event) = event
            && !event.need_rescan()
            && (event.kind.is_access() || !event.paths.iter().any(|path| targets.contains(path)))
        {
            return;
        }
        signal.try_send(()).ok();
    })?;
    let parents: std::collections::BTreeSet<_> =
        sources.watched().filter_map(|f| f.parent()).collect();
    for parent in parents {
        watcher.watch(parent, RecursiveMode::NonRecursive)?;
    }
    Ok(watcher)
}

fn serve(
    mut stream: TcpStream,
    sources: &Sources,
    signal: mpsc::SyncSender<()>,
    events: mpsc::Receiver<()>,
    closed: &AtomicBool,
    overrides: &Overrides,
) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    if let Err(err) = sources.verify_mobile_build() {
        let message =
            "Literal sources changed or became unavailable during packaging. Restart hobel run.";
        eprintln!("hobel run: {message}");
        stream.write_all(&sources::Content::default().frame(Some(message), &BTreeMap::new())?)?;
        return Err(err);
    }
    let watcher = watch(sources, signal);
    let interval = if watcher.is_ok() {
        Duration::from_secs(1)
    } else {
        eprintln!("hobel run: token file notifications unavailable, using polling");
        Duration::from_millis(100)
    };
    let mut last = Vec::new();
    let mut previous = sources::Content::default();
    let mut error = None;
    let mut previous_stamps = None;
    let mut notified = true;
    while !closed.load(Ordering::Acquire) {
        let stamps = sources
            .watched()
            .map(|path| {
                let meta = path.symlink_metadata().ok()?;
                Some((meta.is_file(), meta.len(), meta.modified().ok()?))
            })
            .collect::<Option<Vec<_>>>();
        if !notified && stamps.is_some() && stamps == previous_stamps {
            notified = events.recv_timeout(interval).is_ok();
            continue;
        }
        previous_stamps = stamps;
        match sources.content() {
            Ok(next) => {
                previous = next;
                error = None;
            }
            Err(err) if error.is_none() => {
                previous_stamps = None;
                eprintln!("hobel run: keeping previous dev snapshot: {err}");
                error = Some("Invalid theme or asset. Keeping previous values.");
            }
            Err(_) => {}
        }
        if sources.mobile_baseline.is_some() && overrides.connected.load(Ordering::Acquire) {
            sources.update_mobile(overrides)?;
        }
        let line = {
            let patch = overrides
                .snapshot
                .lock()
                .map_err(|_| io::Error::other("reload channel closed"))?;
            previous.frame(error.or(patch.error.as_deref()), &patch.values)?
        };
        if line != last {
            stream.write_all(&line)?;
            last = line;
        }
        notified = events.recv_timeout(interval).is_ok();
        if notified {
            thread::sleep(Duration::from_millis(5));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "tokens_tests.rs"]
mod tests;
