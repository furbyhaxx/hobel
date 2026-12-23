//! Optional dev token snapshots. Only the receiving worker touches the socket.
use std::collections::BTreeMap;

use super::AppHandle;
use crate::DevReload;

impl<S: 'static> AppHandle<S> {
    /// Receive complete string-valued JSON or TOML theme snapshots from
    /// `hobel run` with `[run] tokens = "tokens.json"`.
    ///
    /// Call from [`App::on_ready`](super::App::on_ready) for one window. The first
    /// registration for that app wins, including across window recreation.
    /// Validate all values before mutating state. Return true for a visible change
    /// to commit it without animation. Rapid updates coalesce before the next drain.
    /// In release builds, on other targets or outside a configured run this is inert.
    pub fn watch_dev_tokens(&self, apply: fn(&mut S, &BTreeMap<String, String>) -> bool) {
        self.start_reload(false, move |state, reload| apply(state, reload.tokens()));
    }

    /// Register one debug snapshot callback from `App::on_ready`. Use instead of
    /// `watch_dev_tokens` for assets and inline reload diagnostics. The first registration
    /// wins. Return true for a visible change. Release builds ignore this registration.
    pub fn watch_dev_reload(&self, apply: fn(&mut S, &DevReload) -> bool) {
        self.start_reload(true, apply);
    }

    fn start_reload(
        &self,
        literals: bool,
        apply: impl Fn(&mut S, &DevReload) -> bool + Copy + Send + 'static,
    ) {
        #[cfg(all(
            debug_assertions,
            any(
                target_os = "windows",
                target_os = "linux",
                target_os = "macos",
                target_os = "android",
                target_os = "ios"
            )
        ))]
        desktop::start(self, literals, apply);
        #[cfg(not(all(
            debug_assertions,
            any(
                target_os = "windows",
                target_os = "linux",
                target_os = "macos",
                target_os = "android",
                target_os = "ios"
            )
        )))]
        let _ = (literals, apply);
    }
}

#[cfg(all(
    debug_assertions,
    any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos",
        target_os = "android",
        target_os = "ios"
    )
))]
pub(super) use desktop::Session;

#[cfg(all(
    debug_assertions,
    any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos",
        target_os = "android",
        target_os = "ios"
    )
))]
mod desktop {
    use std::io::{self, BufRead, BufReader, Read, Write};
    use std::net::{Ipv4Addr, Shutdown, SocketAddrV4, TcpStream};
    use std::sync::{Arc, Mutex, OnceLock, Weak};
    use std::time::Duration;

    use super::{AppHandle, DevReload};
    use crate::app::Shared;

    const MAX_BYTES: u64 = 65_536;

    #[derive(Default)]
    pub(crate) struct Session(OnceLock<TcpStream>);

    impl Drop for Session {
        fn drop(&mut self) {
            if let Some(stream) = self.0.get() {
                stream.shutdown(Shutdown::Both).ok();
            }
        }
    }

    fn endpoint(addr: &str, secret: &str) -> Option<SocketAddrV4> {
        let addr: SocketAddrV4 = addr.parse().ok()?;
        (*addr.ip() == Ipv4Addr::LOCALHOST
            && addr.port() != 0
            && secret.len() == 64
            && secret
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
        .then_some(addr)
    }

    pub(super) fn start<S: 'static>(
        handle: &AppHandle<S>,
        literals: bool,
        apply: impl Fn(&mut S, &DevReload) -> bool + Copy + Send + 'static,
    ) {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let Some((addr, secret)) = crate::app::mobile_reload::credentials() else {
            return;
        };
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let (Some(addr), Some(secret)) = (
            crate::env::var("HOBEL_DEV_TOKENS_ADDR"),
            crate::env::var("HOBEL_DEV_TOKENS_SECRET"),
        ) else {
            return;
        };
        let Some(addr) = endpoint(&addr, &secret) else {
            return;
        };
        if handle.shared.dev_tokens.set(Session::default()).is_err() {
            return;
        }
        let owner = Arc::downgrade(&handle.shared);
        if let Err(err) = std::thread::Builder::new()
            .name("hobel-dev-tokens".into())
            .spawn(move || {
                if let Err(err) = receive(owner, addr, &secret, literals, apply) {
                    eprintln!("hobel run: token stream ended ({err})");
                }
            })
        {
            eprintln!("hobel run: could not start token receiver ({err})");
        }
    }

    fn receive<S: 'static>(
        owner: Weak<Shared<S>>,
        addr: SocketAddrV4,
        secret: &str,
        literals: bool,
        apply: impl Fn(&mut S, &DevReload) -> bool + Copy + Send + 'static,
    ) -> io::Result<()> {
        let timeout = Duration::from_secs(2);
        let mut stream = TcpStream::connect_timeout(&addr.into(), timeout)?;
        stream.set_write_timeout(Some(timeout))?;
        {
            let Some(shared) = owner.upgrade() else {
                return Ok(());
            };
            let Some(session) = shared.dev_tokens.get() else {
                return Ok(());
            };
            if session.0.set(stream.try_clone()?).is_err() {
                return Ok(());
            }
        }
        writeln!(stream, "{secret}")?;
        if cfg!(any(target_os = "android", target_os = "ios"))
            || std::env::var_os("HOBEL_DEV_LITERALS").is_some()
        {
            stream.write_all(if literals { b"L" } else { b"T" })?;
        }
        let mut input = BufReader::new(stream);
        let mut line = Vec::new();
        let pending = Arc::new(Mutex::new(None));
        loop {
            line.clear();
            let limit = if input.fill_buf()?.first() == Some(&b'@') {
                2 * 1024 * 1024
            } else {
                MAX_BYTES
            };
            let n = input
                .by_ref()
                .take(limit + 1)
                .read_until(b'\n', &mut line)?;
            if n == 0 {
                return Ok(());
            }
            if line.last() != Some(&b'\n') {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "incomplete or oversized token frame",
                ));
            }
            let Some(tokens) = DevReload::parse(&line) else {
                continue;
            };
            let Some(shared) = owner.upgrade() else {
                return Ok(());
            };
            // One pending snapshot and at most one queued update, even while hidden.
            if pending.lock().unwrap().replace(tokens).is_some() {
                continue;
            }
            let slot = Arc::clone(&pending);
            AppHandle { shared }.update_if(move |state, tx| {
                let Some(tokens) = slot.lock().unwrap().take() else {
                    return false;
                };
                let changed = apply(state, &tokens);
                if changed {
                    tx.instant();
                }
                changed
            });
        }
    }

    #[cfg(test)]
    mod tests;
}
