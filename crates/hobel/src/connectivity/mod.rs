//! Read the system's current network status or subscribe to changes.
//!
//! An online status is a hint, not a guarantee that a particular server is reachable.
//!
//! ```no_run
//! # use hobel::{App, AppSpec, el, connectivity};
//! let app = App::new(AppSpec::new("Status", (360.0, 320.0), connectivity::NetworkStatus::default, |_, _| el()));
//! let handle = app.handle();
//! let mut subscription = None;
//! app.on_ready(move |_| {
//!     if subscription.is_none() {
//!         let wake = handle.clone();
//!         subscription = Some(connectivity::subscribe(move || {
//!             wake.update(|status, _| *status = connectivity::current());
//!         }));
//!         handle.update(|status, _| *status = connectivity::current());
//!     }
//! }).run();
//! ```

use std::sync::{Arc, Mutex, Weak};

#[cfg(all(target_os = "linux", feature = "dbus", not(test)))]
mod portal;
#[cfg(all(target_arch = "wasm32", not(test)))]
mod web;

/// The default network's transport, when the platform reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetworkKind {
    /// No transport information is available.
    #[default]
    Unknown,
    /// There is no default network.
    None,
    /// Wi-Fi.
    Wifi,
    /// Mobile data.
    Cellular,
    /// Wired Ethernet.
    Ethernet,
    /// A different transport, or a connection known to exist whose transport wasn't reported.
    Other,
}

/// The system's view of the default network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkStatus {
    /// Whether the platform considers internet connectivity available.
    pub online: bool,
    /// The default network's transport.
    pub kind: NetworkKind,
    /// Whether the platform reports metering or a data-saving preference.
    pub metered: bool,
}

impl NetworkStatus {
    /// The status before a backend answers, or on a platform without a monitor.
    /// Treats connectivity as possible so apps can still try requests.
    pub const fn unknown() -> Self {
        Self { online: true, kind: NetworkKind::Unknown, metered: false }
    }

    /// Whether the platform considers internet connectivity available.
    pub const fn online(self) -> bool { self.online }

    /// The default network's transport.
    pub const fn kind(self) -> NetworkKind { self.kind }

    /// Whether the platform reports metering or a data-saving preference.
    pub const fn metered(self) -> bool { self.metered }
}

impl Default for NetworkStatus {
    fn default() -> Self { Self::unknown() }
}

type Wake = dyn Fn() + Send + Sync;

/// Keeps a connectivity subscription active until dropped.
#[must_use = "dropping the subscription stops future notifications"]
pub struct Subscription {
    _wake: Arc<Wake>,
}

struct Monitor {
    status: NetworkStatus,
    listeners: Vec<Weak<Wake>>,
}

impl Monitor {
    const fn new() -> Self {
        Self { status: NetworkStatus::unknown(), listeners: Vec::new() }
    }

    fn subscribe(&mut self, wake: impl Fn() + Send + Sync + 'static) -> Subscription {
        let wake: Arc<Wake> = Arc::new(wake);
        self.listeners.retain(|listener| listener.strong_count() != 0);
        self.listeners.push(Arc::downgrade(&wake));
        Subscription { _wake: wake }
    }

    #[cfg(any(test, target_os = "android", target_arch = "wasm32", all(target_os = "linux", feature = "dbus")))]
    fn update(&mut self, status: NetworkStatus) -> Vec<Arc<Wake>> {
        if self.status == status { return Vec::new(); }
        self.status = status;
        let mut wake = Vec::new();
        self.listeners.retain(|listener| {
            if let Some(listener) = listener.upgrade() {
                wake.push(listener);
                true
            } else {
                false
            }
        });
        wake
    }
}

static MONITOR: Mutex<Monitor> = Mutex::new(Monitor::new());

/// Returns the latest known status without waiting for a platform service.
/// On Linux with the `dbus` feature, the first call starts the portal monitor in the background.
pub fn current() -> NetworkStatus {
    if crate::system_ui::headless() { return NetworkStatus::unknown(); }
    start();
    MONITOR.lock().unwrap_or_else(|e| e.into_inner()).status
}

/// Calls `wake` when the known status changes. Subscribe, then read [`current`] for the initial value.
/// The callback may run on a platform worker: use an app handle or waker to update Hobel state.
/// Dropping the subscription does not cancel a callback that is already in flight.
pub fn subscribe(wake: impl Fn() + Send + Sync + 'static) -> Subscription {
    let subscription = MONITOR.lock().unwrap_or_else(|e| e.into_inner()).subscribe(wake);
    if !crate::system_ui::headless() { start(); }
    subscription
}

impl<S> crate::Cx<S> {
    /// The latest network status. Use [`subscribe`] to wake the app when it changes.
    pub fn network(&self) -> NetworkStatus { current() }
}

fn start() {
    #[cfg(all(target_os = "linux", feature = "dbus", not(test)))]
    portal::start();
    #[cfg(all(target_arch = "wasm32", not(test)))]
    web::start();
}

#[cfg(any(target_os = "android", all(not(test), any(target_arch = "wasm32", all(target_os = "linux", feature = "dbus")))))]
fn publish(status: NetworkStatus) {
    let listeners = MONITOR.lock().unwrap_or_else(|e| e.into_inner()).update(status);
    for wake in listeners { wake(); }
}

#[cfg(target_os = "android")]
pub(crate) fn publish_android(online: bool, kind: i32, metered: bool) {
    publish(android_status(online, kind, metered));
}

#[cfg(any(target_os = "android", test))]
fn android_status(online: bool, kind: i32, metered: bool) -> NetworkStatus {
    let kind = match kind {
        1 => NetworkKind::None,
        2 => NetworkKind::Wifi,
        3 => NetworkKind::Cellular,
        4 => NetworkKind::Ethernet,
        5 => NetworkKind::Other,
        _ => return NetworkStatus::unknown(),
    };
    NetworkStatus { online, kind, metered }
}

#[cfg(any(target_arch = "wasm32", test))]
fn browser_status(online: bool, transport: Option<&str>, effective: Option<&str>, save_data: bool) -> NetworkStatus {
    let kind = if !online {
        NetworkKind::None
    } else {
        match transport {
            Some("wifi") => NetworkKind::Wifi,
            Some("cellular") => NetworkKind::Cellular,
            Some("ethernet") => NetworkKind::Ethernet,
            Some("bluetooth" | "wimax" | "other") => NetworkKind::Other,
            // effectiveType reports link quality, not a radio technology.
            _ if effective.is_some() => NetworkKind::Other,
            _ => NetworkKind::Unknown,
        }
    };
    NetworkStatus { online, kind, metered: online && save_data }
}

#[cfg(any(test, all(target_os = "linux", feature = "dbus")))]
fn portal_status(available: bool, metered: bool, level: u32) -> NetworkStatus {
    let kind = if available { NetworkKind::Unknown } else { NetworkKind::None };
    NetworkStatus { online: available && level == 4, kind, metered: available && metered }
}

#[cfg(test)]
mod tests;
