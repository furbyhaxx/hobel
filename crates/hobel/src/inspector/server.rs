//! One sleeping acceptor per inspected window. Each client has at most one outstanding request.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use mio::{Events, Interest, Poll, Token, Waker};
use serde_json::Value;

use super::protocol::{Request, Response};
#[cfg(not(unix))]
use std::net::{TcpListener as Listener, TcpStream as Stream};
#[cfg(unix)]
use std::os::unix::net::{UnixListener as Listener, UnixStream as Stream};

const MAX_CLIENTS: usize = 8;
const MAX_INPUT: u64 = 64 * 1024;
const MAX_OUTPUT: usize = 16 * 1024 * 1024;
const LISTEN: Token = Token(0);
const STOP: Token = Token(1);

pub(super) enum Message {
    Query(u64, Request, mpsc::Sender<Response>),
    Closed(u64),
}

pub(super) struct Server {
    #[cfg(all(test, unix))]
    pub(super) ready: mpsc::Receiver<std::path::PathBuf>,
    pub(super) inbox: mpsc::Receiver<Message>,
    stop: Waker,
    worker: Option<thread::JoinHandle<()>>,
}

impl Server {
    pub(super) fn start(
        slot: usize,
        wake: impl Fn() -> bool + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let poll = Poll::new()?;
        let stop = Waker::new(poll.registry(), STOP)?;
        let (tx, inbox) = mpsc::sync_channel(MAX_CLIENTS * 2);
        #[cfg(all(test, unix))]
        let (bound, ready) = mpsc::channel();
        let send = Arc::new(move |msg| tx.send(msg).is_ok() && wake());
        let worker = thread::Builder::new()
            .name("hobel-inspect".into())
            .spawn(move || {
                if let Err(err) = listen(
                    slot,
                    poll,
                    send,
                    #[cfg(all(test, unix))]
                    bound,
                ) {
                    eprintln!("hobel inspect: {err}");
                }
            })?;
        Ok(Self {
            inbox,
            stop,
            worker: Some(worker),
            #[cfg(all(test, unix))]
            ready,
        })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if self.stop.wake().is_ok()
            && let Some(worker) = self.worker.take()
        {
            let _ = worker.join();
        }
    }
}

type SendMessage = Arc<dyn Fn(Message) -> bool + Send + Sync>;

fn listen(
    slot: usize,
    mut poll: Poll,
    send: SendMessage,
    #[cfg(all(test, unix))] bound: mpsc::Sender<std::path::PathBuf>,
) -> io::Result<()> {
    #[cfg(unix)]
    let (listener, _path) = local::bind(slot)?;
    #[cfg(not(unix))]
    let listener = Listener::bind((std::net::Ipv4Addr::LOCALHOST, 0))?;
    listener.set_nonblocking(true)?;
    #[cfg(unix)]
    let mut source = mio::net::UnixListener::from_std(listener);
    #[cfg(not(unix))]
    let mut source = mio::net::TcpListener::from_std(listener);
    poll.registry()
        .register(&mut source, LISTEN, Interest::READABLE)?;
    #[cfg(all(test, unix))]
    let _ = bound.send(_path.0.clone());
    #[cfg(unix)]
    let token: Option<String> = None;
    #[cfg(not(unix))]
    let token = {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(io::Error::other)?;
        let secret = u128::from_ne_bytes(bytes);
        let port = source.local_addr()?.port();
        eprintln!(
            "hobel inspect window {slot}: HOBEL_INSPECT_TOKEN={secret:032x} hobel inspect --socket {port}"
        );
        Some(format!("{secret:032x}"))
    };
    let peers = Arc::new(Mutex::new(Vec::<(u64, Stream)>::new()));
    let mut events = Events::with_capacity(2);
    let mut id = 0;
    loop {
        match poll.poll(&mut events, None) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        }
        if events.iter().any(|e| e.token() == STOP) {
            break;
        }
        loop {
            let stream = match source.accept() {
                Ok((peer, _)) => Stream::from(peer),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            let mut open = peers.lock().unwrap();
            if open.len() == MAX_CLIENTS {
                continue;
            }
            id += 1;
            open.push((id, stream.try_clone()?));
            drop(open);
            let clients = peers.clone();
            let send = send.clone();
            let token = token.clone();
            thread::Builder::new()
                .name("hobel-inspect-client".into())
                .spawn(move || {
                    let mut active = false;
                    let _ = serve(stream, token.as_deref(), |req| {
                        active = true;
                        let (reply, rx) = mpsc::channel();
                        if !send(Message::Query(id, req, reply)) {
                            return None;
                        }
                        rx.recv_timeout(Duration::from_secs(10)).ok()
                    });
                    if active {
                        send(Message::Closed(id));
                    }
                    clients.lock().unwrap().retain(|(n, _)| *n != id);
                })?;
        }
    }
    for (_, peer) in peers.lock().unwrap().drain(..) {
        let _ = peer.shutdown(Shutdown::Both);
    }
    Ok(())
}

pub(super) fn serve(
    mut stream: Stream,
    token: Option<&str>,
    mut query: impl FnMut(Request) -> Option<Response>,
) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut input = BufReader::new(stream.try_clone()?);
    let mut line = Vec::new();
    if let Some(token) = token {
        input.by_ref().take(34).read_until(b'\n', &mut line)?;
        if line.strip_suffix(b"\n") != Some(token.as_bytes()) {
            return Ok(());
        }
    }
    let mut previous = None;
    loop {
        line.clear();
        input
            .by_ref()
            .take(MAX_INPUT)
            .read_until(b'\n', &mut line)?;
        if !line.ends_with(b"\n") {
            return Ok(());
        }
        let parsed = serde_json::from_slice::<Value>(&line).map_err(|e| e.to_string());
        let mut response = match parsed
            .as_ref()
            .map_err(Clone::clone)
            .and_then(Request::parse)
        {
            Ok(req) => match query(req) {
                Some(response) => response,
                None => return Ok(()),
            },
            Err(e) => Response::Error(e),
        };
        if let Response::TreeSnapshot(tree) = &mut response {
            let changed = super::probe::changed(&mut previous, tree);
            if !changed && parsed.is_ok_and(|v| v["if_changed"] == true) {
                response = Response::Ack;
            }
        }
        let mut bytes = serde_json::to_vec(&response.json())?;
        if bytes.len() >= MAX_OUTPUT {
            bytes = serde_json::to_vec(&Response::Error("snapshot exceeds 16 MiB".into()).json())?;
        }
        bytes.push(b'\n');
        stream.write_all(&bytes)?;
    }
}

#[cfg(unix)]
mod local {
    use super::*;
    use std::fs;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    use std::path::PathBuf;

    pub(super) struct Published(pub(super) PathBuf, u64, u64);

    impl Drop for Published {
        fn drop(&mut self) {
            if fs::symlink_metadata(&self.0).is_ok_and(|m| (m.dev(), m.ino()) == (self.1, self.2)) {
                let _ = fs::remove_file(&self.0);
            }
        }
    }

    pub(super) fn bind(slot: usize) -> io::Result<(Listener, Published)> {
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .map_or_else(|| fs::canonicalize("/tmp"), Ok)?;
        let dir = fs::symlink_metadata(&base)?;
        let uid = rustix::process::geteuid().as_raw();
        if !base.is_absolute()
            || !dir.is_dir()
            || (dir.uid() != uid && dir.uid() != 0)
            || (dir.mode() & 0o022 != 0 && dir.mode() & 0o1000 == 0)
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "unsafe inspector socket directory",
            ));
        }
        let suffix = if slot == 0 {
            String::new()
        } else {
            format!("-{slot}")
        };
        let path = base.join(format!("hobel-inspect-{}{suffix}.sock", std::process::id()));
        // Publish atomically after chmod, even with a permissive umask in a shared sticky directory.
        let private = base.join(format!(
            ".hi-{:016x}",
            getrandom::u64().map_err(io::Error::other)?
        ));
        fs::DirBuilder::new().mode(0o700).create(&private)?;
        let tmp = private.join("s");
        let result = (|| {
            let listener = Listener::bind(&tmp)?;
            fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?;
            let meta = fs::symlink_metadata(&tmp)?;
            fs::hard_link(&tmp, &path)?;
            eprintln!("hobel inspect --socket {}", path.display());
            Ok((listener, Published(path, meta.dev(), meta.ino())))
        })();
        let _ = fs::remove_file(tmp);
        let _ = fs::remove_dir(private);
        result
    }
}
