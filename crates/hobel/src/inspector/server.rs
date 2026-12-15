//! One sleeping acceptor per inspected window. Each client has at most one outstanding request.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use mio::{Events, Interest, Poll, Token, Waker};
use serde_json::Value;

use super::protocol::{Request, Response};
#[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
use std::os::unix::net::{UnixListener, UnixStream};

const MAX_CLIENTS: usize = 8;
const MAX_INPUT: u64 = 64 * 1024;
pub(super) const MAX_OUTPUT: usize = 16 * 1024 * 1024;
const LISTEN: Token = Token(0);
const STOP: Token = Token(1);

pub(crate) enum Message {
    Query(u64, Request, mpsc::Sender<Response>),
    Closed(u64),
}

pub(crate) struct Server {
    #[cfg(all(test, unix, not(any(target_os = "android", target_os = "ios"))))]
    pub(super) ready: Option<mpsc::Receiver<std::path::PathBuf>>,
    #[cfg(test)]
    pub(super) tcp_port: Option<u16>,
    pub(crate) inbox: mpsc::Receiver<Message>,
    stop: Waker,
    worker: Option<thread::JoinHandle<()>>,
}

impl Server {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(super) fn start(
        slot: usize,
        wake: impl Fn() -> bool + Send + Sync + 'static,
    ) -> io::Result<Self> {
        #[cfg(not(unix))]
        {
            let mut bytes = [0; 16];
            getrandom::fill(&mut bytes).map_err(io::Error::other)?;
            let secret = format!("{:032x}", u128::from_ne_bytes(bytes));
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let port = listener.local_addr()?.port();
            let server = Self::tcp(listener, secret.clone(), wake)?;
            eprintln!(
                "hobel inspect window {slot}: HOBEL_INSPECT_TOKEN={secret} hobel inspect --socket {port}"
            );
            Ok(server)
        }
        #[cfg(unix)]
        {
            #[cfg(test)]
            let (bound, ready) = mpsc::channel();
            let server = Self::spawn(wake, move |poll, send| {
                let (listener, published) = local::bind(slot)?;
                listener.set_nonblocking(true)?;
                let mut source = mio::net::UnixListener::from_std(listener);
                poll.registry()
                    .register(&mut source, LISTEN, Interest::READABLE)?;
                #[cfg(test)]
                bound.send(published.0.clone()).ok();
                let _published = published;
                listen(poll, send, None, || {
                    source.accept().map(|(peer, _)| UnixStream::from(peer))
                })
            })?;
            #[cfg(test)]
            let server = {
                let mut server = server;
                server.ready = Some(ready);
                server
            };
            Ok(server)
        }
    }

    #[cfg_attr(not(any(test, target_os = "android", target_os = "ios")), allow(dead_code))]
    pub(crate) fn start_tcp(
        port: u16,
        token: String,
        wake: impl Fn() -> bool + Send + Sync + 'static,
    ) -> io::Result<Self> {
        if !super::valid_token(&token) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid inspector token",
            ));
        }
        Self::tcp(TcpListener::bind((Ipv4Addr::LOCALHOST, port))?, token, wake)
    }

    fn tcp(
        listener: TcpListener,
        token: String,
        wake: impl Fn() -> bool + Send + Sync + 'static,
    ) -> io::Result<Self> {
        #[cfg(test)]
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let mut source = mio::net::TcpListener::from_std(listener);
        let server = Self::spawn(wake, move |poll, send| {
            poll.registry()
                .register(&mut source, LISTEN, Interest::READABLE)?;
            listen(poll, send, Some(Arc::from(token)), || {
                source.accept().map(|(peer, _)| TcpStream::from(peer))
            })
        })?;
        #[cfg(test)]
        let server = {
            let mut server = server;
            server.tcp_port = Some(port);
            server
        };
        Ok(server)
    }

    fn spawn(
        wake: impl Fn() -> bool + Send + Sync + 'static,
        run: impl FnOnce(Poll, SendMessage) -> io::Result<()> + Send + 'static,
    ) -> io::Result<Self> {
        let poll = Poll::new()?;
        let stop = Waker::new(poll.registry(), STOP)?;
        let (tx, inbox) = mpsc::sync_channel(MAX_CLIENTS * 2);
        let send = Arc::new(move |msg| tx.send(msg).is_ok() && wake());
        let worker = thread::Builder::new()
            .name("hobel-inspect".into())
            .spawn(move || {
                if let Err(err) = run(poll, send) {
                    eprintln!("hobel inspect: {err}");
                }
            })?;
        Ok(Self {
            inbox,
            stop,
            worker: Some(worker),
            #[cfg(all(test, unix, not(any(target_os = "android", target_os = "ios"))))]
            ready: None,
            #[cfg(test)]
            tcp_port: None,
        })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if self.stop.wake().is_ok()
            && let Some(worker) = self.worker.take()
        {
            worker.join().ok();
        }
    }
}

type SendMessage = Arc<dyn Fn(Message) -> bool + Send + Sync>;

fn listen<S: Socket>(
    mut poll: Poll,
    send: SendMessage,
    token: Option<Arc<str>>,
    mut accept: impl FnMut() -> io::Result<S>,
) -> io::Result<()> {
    let peers = Arc::new(Mutex::new(Vec::<(u64, S)>::new()));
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
            let stream = match accept() {
                Ok(peer) => peer,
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
                    serve(stream, token.as_deref(), |req| {
                        active = true;
                        let (reply, rx) = mpsc::channel();
                        if !send(Message::Query(id, req, reply)) {
                            return None;
                        }
                        rx.recv_timeout(Duration::from_secs(15)).ok()
                    })
                    .ok();
                    if active {
                        send(Message::Closed(id));
                    }
                    clients.lock().unwrap().retain(|(n, _)| *n != id);
                })?;
        }
    }
    for (_, peer) in peers.lock().unwrap().drain(..) {
        peer.shutdown(Shutdown::Both).ok();
    }
    Ok(())
}

trait Socket: Read + Write + Send + Sized + 'static {
    fn try_clone(&self) -> io::Result<Self>;
    fn configure(&self) -> io::Result<()>;
    fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()>;
    fn shutdown(&self, how: Shutdown) -> io::Result<()>;
}

macro_rules! socket {
    ($ty:ty) => {
        impl Socket for $ty {
            fn try_clone(&self) -> io::Result<Self> {
                self.try_clone()
            }

            fn configure(&self) -> io::Result<()> {
                self.set_nonblocking(false)?;
                self.set_write_timeout(Some(Duration::from_secs(5)))
            }

            fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
                self.set_read_timeout(timeout)
            }

            fn shutdown(&self, how: Shutdown) -> io::Result<()> {
                self.shutdown(how)
            }
        }
    };
}

socket!(TcpStream);
#[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
socket!(UnixStream);

fn serve(
    mut stream: impl Socket,
    token: Option<&str>,
    mut query: impl FnMut(Request) -> Option<Response>,
) -> io::Result<()> {
    stream.configure()?;
    let mut input = BufReader::new(stream.try_clone()?);
    let mut line = Vec::new();
    if let Some(token) = token {
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        input
            .by_ref()
            .take(token.len() as u64 + 1)
            .read_until(b'\n', &mut line)?;
        if line.strip_suffix(b"\n") != Some(token.as_bytes()) {
            return Ok(());
        }
    }
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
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
        let oversized = if matches!(&response, Response::Screenshot { .. } | Response::BurstFrame { .. }) {
            "image exceeds 16 MiB response limit"
        } else {
            "snapshot exceeds 16 MiB"
        };
        let mut bytes = serde_json::to_vec(&response.json())?;
        if bytes.len() >= MAX_OUTPUT {
            bytes = serde_json::to_vec(&Response::Error(oversized.into()).json())?;
        }
        bytes.push(b'\n');
        stream.write_all(&bytes)?;
    }
}

#[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
mod local {
    use super::*;
    use std::fs;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    use std::path::PathBuf;

    pub(super) struct Published(pub(super) PathBuf, u64, u64);

    impl Drop for Published {
        fn drop(&mut self) {
            if fs::symlink_metadata(&self.0).is_ok_and(|m| (m.dev(), m.ino()) == (self.1, self.2)) {
                fs::remove_file(&self.0).ok();
            }
        }
    }

    pub(super) fn bind(slot: usize) -> io::Result<(UnixListener, Published)> {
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
            let listener = UnixListener::bind(&tmp)?;
            fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?;
            let meta = fs::symlink_metadata(&tmp)?;
            fs::hard_link(&tmp, &path)?;
            eprintln!("hobel inspect --socket {}", path.display());
            Ok((listener, Published(path, meta.dev(), meta.ino())))
        })();
        fs::remove_file(tmp).ok();
        fs::remove_dir(private).ok();
        result
    }
}
