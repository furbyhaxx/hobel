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
use std::time::{Duration, Instant};

use notify::{RecursiveMode, Watcher};

use crate::CliError;
use crate::config::{ResolvedRunConfig, strip_windows_verbatim};

const MAX_BYTES: usize = 65_536;
const TIMEOUT: Duration = Duration::from_millis(500);
const ADDR: &str = "HOBEL_DEV_TOKENS_ADDR";
const SECRET: &str = "HOBEL_DEV_TOKENS_SECRET";

pub(crate) struct TokenServer {
    file: PathBuf,
    pub(crate) addr: SocketAddr,
    pub(crate) secret: String,
    stop: Arc<AtomicBool>,
    wake: mpsc::SyncSender<()>,
    worker: Option<thread::JoinHandle<()>>,
}

impl TokenServer {
    pub(crate) fn for_mobile(cfg: &ResolvedRunConfig) -> Result<Option<Self>, CliError> {
        Self::configured(cfg, !cfg.release)
    }

    pub(crate) fn for_run(cfg: &ResolvedRunConfig) -> Result<Option<Self>, CliError> {
        Self::configured(cfg, !cfg.release && cfg.profile.is_none())
    }

    fn configured(cfg: &ResolvedRunConfig, enabled: bool) -> Result<Option<Self>, CliError> {
        let Some(relative) = &cfg.hobel_config.run.tokens else {
            return Ok(None);
        };
        if !enabled {
            return Ok(None);
        }
        let base = cfg
            .config_source
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(&cfg.meta.crate_dir);
        let path = base.join(relative);
        Self::start(base, &path).map(Some).map_err(|err| {
            CliError::new(format!(
                "cannot start run.tokens for {}: {err}",
                path.display()
            ))
        })
    }

    fn start(base: &Path, path: &Path) -> io::Result<Self> {
        if !path.symlink_metadata()?.is_file() {
            return Err(io::Error::other("expected a regular token file"));
        }
        let file = strip_windows_verbatim(path.canonicalize()?);
        if !file.starts_with(strip_windows_verbatim(base.canonicalize()?)) {
            return Err(io::Error::other(
                "run.tokens points outside the config directory",
            ));
        }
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
        let source = file.clone();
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
                                if let Err(err) = serve(stream, &source, signal, events, &closed)
                                    && !closed.load(Ordering::Acquire)
                                {
                                    eprintln!("hobel run: token stream ended: {err}");
                                }
                                return;
                            }
                        }
                        Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                            let _ = events.recv_timeout(Duration::from_millis(20));
                        }
                        Err(err) => {
                            eprintln!("hobel run: token listener stopped: {err}");
                            return;
                        }
                    }
                }
            })?;
        Ok(Self {
            file,
            addr,
            secret,
            stop,
            wake,
            worker: Some(worker),
        })
    }

    pub(super) fn excluded_paths(&self) -> impl Iterator<Item = &PathBuf> {
        std::iter::once(&self.file)
    }

    pub(super) fn exclude(&self, files: &mut Vec<(String, PathBuf)>) {
        files.retain(|(_, path)| *path != self.file);
    }

    pub(super) fn apply_env(&self, cmd: &mut Command) {
        cmd.env(ADDR, self.addr.to_string())
            .env(SECRET, &self.secret);
    }
}

impl Drop for TokenServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.wake.try_send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn authenticate(stream: &mut TcpStream, expected: &[u8]) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    let deadline = Instant::now() + TIMEOUT;
    let mut request = [0; 65];
    let mut remaining = &mut request[..];
    while !remaining.is_empty() {
        let timeout = deadline
            .checked_duration_since(Instant::now())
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

fn snapshot(path: &Path) -> io::Result<Vec<u8>> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() > MAX_BYTES as u64 {
        return Err(io::Error::other(
            "expected a regular file up to 65536 bytes",
        ));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != meta.len() || path.metadata()?.modified()? != meta.modified()? {
        return Err(io::Error::other("file changed during read"));
    }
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

fn watch(file: &Path, signal: mpsc::SyncSender<()>) -> notify::Result<notify::RecommendedWatcher> {
    let target = file.to_owned();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if let Ok(event) = event
            && !event.need_rescan()
            && (event.kind.is_access() || !event.paths.contains(&target))
        {
            return;
        }
        let _ = signal.try_send(());
    })?;
    watcher.watch(file.parent().unwrap_or(file), RecursiveMode::NonRecursive)?;
    Ok(watcher)
}

fn serve(
    mut stream: TcpStream,
    file: &Path,
    signal: mpsc::SyncSender<()>,
    events: mpsc::Receiver<()>,
    closed: &AtomicBool,
) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let watcher = watch(file, signal);
    let interval = if watcher.is_ok() {
        Duration::from_secs(1)
    } else {
        eprintln!("hobel run: token file notifications unavailable, using polling");
        Duration::from_millis(100)
    };
    let mut last = Vec::new();
    let mut last_error = None;
    while !closed.load(Ordering::Acquire) {
        match snapshot(file) {
            Ok(line) => {
                last_error = None;
                if line != last {
                    stream.write_all(&line)?;
                    last = line;
                }
            }
            Err(err) if last_error != Some(err.kind()) => {
                eprintln!(
                    "hobel run: keeping previous tokens for {}: {err}",
                    file.display()
                );
                last_error = Some(err.kind());
            }
            Err(_) => {}
        }
        if events.recv_timeout(interval).is_ok() {
            thread::sleep(Duration::from_millis(5));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "tokens_tests.rs"]
mod tests;
