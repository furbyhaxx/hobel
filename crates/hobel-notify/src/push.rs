#![forbid(unsafe_code)]

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use machine::{Effect, Event, State, step};

mod machine;
#[cfg(test)]
#[path = "push_tests.rs"]
mod tests;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(target_arch = "wasm32")]
pub(super) use web::receive_web_message;

/// The service that routes pushes to an endpoint or token.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PushTransport {
    /// The browser's Web Push service.
    WebPush,
    /// An app-owned UnifiedPush connector.
    UnifiedPush,
    /// An app-owned Firebase Cloud Messaging connector.
    Fcm,
    /// An app-owned Apple Push Notification service connector.
    Apns,
    /// An app-defined transport, identified by name.
    Custom(String),
}

/// The address and optional Web Push encryption keys to send to the app's server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PushSubscription {
    endpoint: String,
    transport: PushTransport,
    p256dh: Option<String>,
    auth: Option<String>,
}

impl PushSubscription {
    /// Builds a subscription from an endpoint URL or an opaque device token.
    pub fn new(transport: PushTransport, endpoint: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            transport,
            p256dh: None,
            auth: None,
        }
    }

    /// Adds the base64url-encoded public encryption key and authentication secret for Web Push.
    pub fn with_keys(mut self, p256dh: impl Into<String>, auth: impl Into<String>) -> Self {
        self.p256dh = Some(p256dh.into());
        self.auth = Some(auth.into());
        self
    }

    /// The endpoint URL or opaque token supplied by the transport.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// The transport that issued this subscription.
    pub fn transport(&self) -> &PushTransport {
        &self.transport
    }

    /// The base64url-encoded public encryption key, if supplied.
    pub fn p256dh(&self) -> Option<&str> {
        self.p256dh.as_deref()
    }

    /// The base64url-encoded authentication secret, if supplied.
    pub fn auth(&self) -> Option<&str> {
        self.auth.as_deref()
    }
}

/// A remote message delivered by a browser worker or an app-owned transport.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PushMessage {
    /// The sender's message identifier, when supplied.
    pub id: Option<String>,
    /// The optional title supplied by the sender.
    pub title: Option<String>,
    /// The optional body supplied by the sender.
    pub body: Option<String>,
    /// The application-defined payload bytes.
    pub payload: Vec<u8>,
    /// Additional string key-value pairs from the sender.
    pub info: Vec<(String, String)>,
}

/// The latest remote push registration state in this process.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum PushStatus {
    /// No registration has been recorded, or it was cleared.
    #[default]
    Unregistered,
    /// A push registration request is in progress.
    Registering,
    /// The current endpoint or device token.
    Registered(PushSubscription),
    /// The browser denied permission for push notifications.
    Denied,
    /// The requested transport is not available here.
    Unsupported,
    /// Registration failed, with the reason.
    Failed(String),
}

/// Why a push registration request failed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PushError {
    /// The VAPID public key is not a base64url-encoded uncompressed P-256 public key.
    InvalidVapidKey,
    /// The browser denied permission for push notifications.
    PermissionDenied,
    /// The page has no service worker registration.
    NoServiceWorker,
    /// The platform or browser context does not provide the requested transport.
    Unsupported,
    /// Registration failed or was superseded, with the reason.
    Failed(String),
}

impl fmt::Display for PushError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVapidKey => f.write_str("invalid VAPID public key"),
            Self::PermissionDenied => f.write_str("push notification permission denied"),
            Self::NoServiceWorker => f.write_str("no service worker registration for this page"),
            Self::Unsupported => f.write_str("requested push transport is unavailable"),
            Self::Failed(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for PushError {}

type Registration = Result<PushSubscription, PushError>;
type Reply<T> = Box<dyn FnOnce(T) + Send>;
type Handler<T> = Arc<dyn Fn(T) + Send + Sync>;

static STATE: Mutex<State> = Mutex::new(State::new());

/// Installs or replaces the incoming push handler. Call it at launch and treat messages as
/// untrusted input. Up to 32 early messages of at most 64 KiB each are buffered in arrival order;
/// when full, the oldest is dropped. The handler may run on the delivery thread.
pub fn on_push_message(f: impl Fn(PushMessage) + Send + Sync + 'static) {
    dispatch(Event::OnMessage(Arc::new(f)));
    #[cfg(target_arch = "wasm32")]
    crate::web::listen_for_worker_messages();
}

/// Installs or replaces the registration handler. It receives the current status immediately
/// and later changes on the thread that reported them. Wake the app's loop from the handler.
pub fn on_push_token(f: impl Fn(PushStatus) + Send + Sync + 'static) {
    dispatch(Event::OnToken(Arc::new(f)));
}

/// Reads the in-process registration status without querying any transport.
pub fn push_status() -> PushStatus {
    STATE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .status()
}

/// Queues registration with the user's chosen Android distributor package. The optional
/// VAPID key is the server's uncompressed P-256 public key in base64url. Observe the result
/// and endpoint rotations with [`on_push_token`]. Requires the UnifiedPush manifest receiver
/// and an attached Hobel host. Other platforms return [`PushError::Unsupported`].
pub fn register_unified_push(distributor: &str, vapid: Option<&str>) -> Result<(), PushError> {
    if distributor.trim().is_empty() {
        return Err(PushError::Failed("missing distributor package".into()));
    }
    if vapid.is_some_and(|key| decode_vapid_key(key).is_none()) {
        return Err(PushError::InvalidVapidKey);
    }
    #[cfg(target_os = "android")]
    return crate::android::unified_push(
        Some(distributor),
        vapid.map(|key| key.trim_end_matches('=')),
    );
    #[cfg(not(target_os = "android"))]
    Err(PushError::Unsupported)
}

/// Queues removal of the Android UnifiedPush registration, including its connection token.
/// Unlike [`unregister_push`], this also contacts the distributor. Observe [`on_push_token`]
/// for local completion; delivery of the broadcast is not guaranteed.
pub fn unregister_unified_push() -> Result<(), PushError> {
    #[cfg(target_os = "android")]
    return crate::android::unified_push(None, None);
    #[cfg(not(target_os = "android"))]
    Err(PushError::Unsupported)
}

#[cfg(any(target_os = "android", test))]
pub(crate) fn android_status(code: i32, value: String) -> Option<PushStatus> {
    let transport = match code {
        0 => return Some(PushStatus::Unregistered),
        1 => return Some(PushStatus::Registering),
        2 => PushTransport::UnifiedPush,
        3 => PushTransport::Fcm,
        4 => return Some(PushStatus::Failed(value)),
        _ => return None,
    };
    (!value.trim().is_empty())
        .then(|| PushStatus::Registered(PushSubscription::new(transport, value)))
}

#[cfg(target_os = "android")]
pub(crate) fn receive_android_status(status: PushStatus) {
    dispatch(Event::HostStatus(status));
}

/// Subscribes to Web Push in a secure browser context. Call from a user gesture after registering
/// the page's service worker. Supply the base64url VAPID public key (optional `=` padding).
/// Invalid encoding or key format is rejected without changing the current registration state.
/// The browser checks the point itself. On native targets, a well-formed key reports
/// [`PushError::Unsupported`]. A superseded request replies with
/// [`PushError::Failed`] instead of publishing its stale result.
pub fn register_web_push(
    vapid_public_key_b64url: &str,
    reply: impl FnOnce(Result<PushSubscription, PushError>) + Send + 'static,
) {
    let Some(key) = decode_vapid_key(vapid_public_key_b64url) else {
        crate::caught("a push registration reply", (), || {
            reply(Err(PushError::InvalidVapidKey))
        });
        return;
    };
    dispatch(Event::Register {
        key,
        reply: Box::new(reply),
    });
}

/// Clears the registration status and buffered messages, keeping the handlers installed.
/// In a browser it also unsubscribes any active Web Push subscription for the page. The reply
/// is false if browser cleanup fails or is superseded. Native hosts must unregister with
/// their distributor themselves; the local reset replies true.
pub fn unregister_push(reply: impl FnOnce(bool) + Send + 'static) {
    dispatch(Event::Unregister(Box::new(reply)));
}

/// Reports the latest endpoint or token from an app-owned push connector.
pub fn deliver_push_registration(subscription: PushSubscription) {
    dispatch(Event::HostStatus(PushStatus::Registered(subscription)));
}

/// Reports a registration failure from an app-owned push connector.
pub fn deliver_push_failure(reason: impl Into<String>) {
    dispatch(Event::HostStatus(PushStatus::Failed(reason.into())));
}

/// Delivers an incoming message to the app, even if it has not yet reported a registration.
/// This does not post a local notification.
pub fn deliver_push_message(message: PushMessage) {
    dispatch(Event::Message(message));
}

fn dispatch(event: Event) {
    let effects = step(
        &mut STATE.lock().unwrap_or_else(PoisonError::into_inner),
        event,
    );
    for effect in effects {
        match effect {
            Effect::Status(f, status) => {
                crate::caught("a push registration handler", (), || f(status))
            }
            Effect::Message(f, message) => {
                crate::caught("a push message handler", (), || f(message))
            }
            Effect::RegistrationReply(f, result) => {
                crate::caught("a push registration reply", (), || f(result))
            }
            Effect::UnregisterReply(f, ok) => {
                crate::caught("a push unregistration reply", (), || f(ok))
            }
            Effect::DropMessageHandler(old) => drop(old),
            Effect::DropTokenHandler(old) => drop(old),
            Effect::Subscribe(attempt, key) => {
                #[cfg(target_arch = "wasm32")]
                web::subscribe(attempt, key);
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let _ = key;
                    dispatch(Event::RegistrationFinished(
                        attempt,
                        Err(PushError::Unsupported),
                    ));
                }
            }
            Effect::Unsubscribe(attempt) => {
                #[cfg(target_arch = "wasm32")]
                web::unsubscribe(attempt);
                #[cfg(not(target_arch = "wasm32"))]
                dispatch(Event::UnregistrationFinished(attempt, true));
            }
        }
    }
}

fn decode_vapid_key(encoded: &str) -> Option<[u8; 65]> {
    let encoded = encoded.strip_suffix('=').unwrap_or(encoded);
    if encoded.len() != 87 {
        return None;
    }
    fn sextet(byte: u8) -> Option<u8> {
        match byte {
            b'A'..=b'Z' => Some(byte - b'A'),
            b'a'..=b'z' => Some(byte - b'a' + 26),
            b'0'..=b'9' => Some(byte - b'0' + 52),
            b'-' => Some(62),
            b'_' => Some(63),
            _ => None,
        }
    }

    let mut key = [0; 65];
    for (src, out) in encoded.as_bytes().chunks(4).zip(key.chunks_mut(3)) {
        let (a, b, c) = (sextet(src[0])?, sextet(src[1])?, sextet(src[2])?);
        out[0] = a << 2 | b >> 4;
        out[1] = b << 4 | c >> 2;
        if out.len() == 3 {
            out[2] = c << 6 | sextet(src[3])?;
        } else if c & 3 != 0 {
            return None;
        }
    }
    (key[0] == 4).then_some(key)
}
