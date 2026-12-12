#![allow(unsafe_code)]

mod api;

use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr::{self, NonNull};
use std::time::Duration;
use hobel_core::time::{Instant, now};

use super::{AudioRouteDevice, AudioRouteError, device};
use api::{Api, Context, Mainloop, Operation, ServerInfo, SinkInfo};

const TIMEOUT: Duration = Duration::from_millis(500);
const CONTEXT_READY: i32 = 4;
const CONTEXT_FAILED: i32 = 5;
const OPERATION_RUNNING: i32 = 0;
const SINK_RUNNING: i32 = 0;
const PORT_UNAVAILABLE: i32 = 1;

struct Connection {
    api: &'static Api,
    mainloop: NonNull<Mainloop>,
    context: NonNull<Context>,
    deadline: Instant,
}

impl Connection {
    fn new() -> Result<Self, AudioRouteError> {
        let api = api::get().ok_or(AudioRouteError::Unsupported)?;
        // SAFETY: This thread owns the simple mainloop and its context. Callbacks run only in iterate.
        unsafe {
            let mainloop = NonNull::new((api.mainloop_new)())
                .ok_or_else(|| failure("could not create PulseAudio mainloop"))?;
            let Some(context) = NonNull::new((api.context_new)(
                (api.mainloop_api)(mainloop.as_ptr()),
                c"Hobel audio routes".as_ptr(),
            )) else {
                (api.mainloop_free)(mainloop.as_ptr());
                return Err(failure("could not create PulseAudio context"));
            };
            let mut conn = Self {
                api,
                mainloop,
                context,
                deadline: now() + TIMEOUT,
            };
            // PA_CONTEXT_NOAUTOSPAWN. Do not start a daemon on systems without one.
            if (api.connect)(context.as_ptr(), ptr::null(), 1, ptr::null()) < 0 {
                return Err(AudioRouteError::Unsupported);
            }
            conn.wait(|| (api.context_state)(context.as_ptr()) == CONTEXT_READY)
                .map_err(|_| AudioRouteError::Unsupported)?;
            Ok(conn)
        }
    }

    fn wait(&mut self, done: impl Fn() -> bool) -> Result<(), AudioRouteError> {
        while !done() {
            // SAFETY: The mainloop and context are live and accessed only here.
            unsafe {
                if (self.api.context_state)(self.context.as_ptr()) >= CONTEXT_FAILED {
                    return Err(self.error());
                }
                if now() >= self.deadline {
                    return Err(failure("PulseAudio route request timed out"));
                }
                let n = (self.api.iterate)(self.mainloop.as_ptr(), 0, ptr::null_mut());
                if n < 0 {
                    return Err(self.error());
                }
                if n == 0 {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
        Ok(())
    }

    fn operation(&mut self, raw: *mut Operation) -> Result<(), AudioRouteError> {
        let op = NonNull::new(raw).ok_or_else(|| self.error())?;
        let api = self.api;
        // SAFETY: We own op; cancellation prevents further callbacks before caller context goes out of scope.
        unsafe {
            let result = self.wait(|| (api.operation_state)(op.as_ptr()) != OPERATION_RUNNING);
            (api.operation_cancel)(op.as_ptr());
            (api.operation_unref)(op.as_ptr());
            result
        }
    }

    fn error(&self) -> AudioRouteError {
        // SAFETY: The context is live; pa_strerror returns a static C string or null.
        let message = unsafe {
            let code = (self.api.errno)(self.context.as_ptr());
            if code == 0 {
                String::new()
            } else {
                text((self.api.strerror)(code))
            }
        };
        failure(if message.is_empty() {
            "PulseAudio route request failed".into()
        } else {
            format!("PulseAudio: {message}")
        })
    }

    fn routes(&mut self) -> Result<Vec<Route>, AudioRouteError> {
        let mut default = String::new();
        let mut routes = SinkList::default();
        let context = self.context.as_ptr();
        // SAFETY: Each data pointer stays valid until the synchronous waiter completes or cancels.
        self.operation(unsafe {
            (self.api.server_info)(context, Some(server), (&mut default as *mut String).cast())
        })?;
        // SAFETY: `routes` stays live until the sink enumeration completes or is cancelled.
        self.operation(unsafe {
            (self.api.sink_info)(context, Some(sink), (&mut routes as *mut SinkList).cast())
        })?;
        if !routes.complete {
            return Err(self.error());
        }
        for route in &mut routes.entries {
            route.device.is_default =
                route.sink == default && route.port.as_ref().is_none_or(|(_, active)| *active);
        }
        Ok(routes.entries)
    }

    fn select(&mut self, id: &str) -> Result<(), AudioRouteError> {
        let route = self
            .routes()?
            .into_iter()
            .find(|r| r.device.id == id)
            .ok_or(AudioRouteError::NotFound)?;
        let sink = CString::new(route.sink).map_err(|_| AudioRouteError::NotFound)?;
        let context = self.context.as_ptr();
        let mut ok = false;
        let out = (&mut ok as *mut bool).cast();
        if let Some((name, false)) = route.port {
            let port = CString::new(name).map_err(|_| AudioRouteError::NotFound)?;
            // SAFETY: The operation is waited on before the result or names go out of scope.
            self.operation(unsafe {
                (self.api.set_port)(context, sink.as_ptr(), port.as_ptr(), Some(success), out)
            })?;
            if !ok {
                return Err(self.error());
            }
            ok = false;
        }
        // SAFETY: Same lifetime as the port operation above.
        self.operation(unsafe {
            (self.api.set_default)(context, sink.as_ptr(), Some(success), out)
        })?;
        if !ok {
            return Err(self.error());
        }
        Ok(())
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        // SAFETY: Each handle is owned by this connection; release the context before the loop.
        unsafe {
            (self.api.disconnect)(self.context.as_ptr());
            (self.api.context_unref)(self.context.as_ptr());
            (self.api.mainloop_free)(self.mainloop.as_ptr());
        }
    }
}

fn failure(message: impl Into<String>) -> AudioRouteError {
    AudioRouteError::Failed(message.into())
}

struct Route {
    sink: String,
    port: Option<(String, bool)>,
    device: AudioRouteDevice,
}

#[derive(Default)]
struct SinkList {
    entries: Vec<Route>,
    complete: bool,
}

unsafe extern "C" fn server(_: *mut Context, info: *const ServerInfo, user: *mut c_void) {
    // SAFETY: PulseAudio keeps info valid for this call; the waiter owns user_data.
    unsafe {
        if let Some(info) = info.as_ref() {
            *user.cast::<String>() = text(info.default_sink);
        }
    }
}

unsafe extern "C" fn sink(_: *mut Context, info: *const SinkInfo, eol: i32, user: *mut c_void) {
    // SAFETY: PulseAudio keeps the sink and ports valid for this callback; user points to SinkList.
    unsafe {
        let result = &mut *user.cast::<SinkList>();
        if eol != 0 {
            result.complete = eol > 0;
            return;
        }
        let Some(info) = info.as_ref() else { return };
        let sink = text(info.name);
        if sink.is_empty() {
            return;
        }
        let name = text(info.description);
        let first = result.entries.len();
        if !info.ports.is_null() {
            for i in 0..info.n_ports as usize {
                let raw = *info.ports.add(i);
                let Some(port) = raw.as_ref() else { continue };
                let active = ptr::eq(raw, info.active_port);
                if !active && port.available == PORT_UNAVAILABLE {
                    continue;
                }
                let port_id = text(port.name);
                if port_id.is_empty() {
                    continue;
                }
                let port_name = text(port.description);
                result.entries.push(Route {
                    sink: sink.clone(),
                    device: AudioRouteDevice {
                        id: format!("{sink}/{port_id}"),
                        name: if name.is_empty() {
                            port_name
                        } else if port_name.is_empty() {
                            name.clone()
                        } else {
                            format!("{name} — {port_name}")
                        },
                        kind: device::pulse_kind(&sink, &port_id),
                        is_default: false,
                        is_active: active && info.state == SINK_RUNNING,
                    },
                    port: Some((port_id, active)),
                });
            }
        }
        if result.entries.len() == first {
            result.entries.push(Route {
                device: AudioRouteDevice {
                    id: sink.clone(),
                    name,
                    kind: device::pulse_kind(&sink, ""),
                    is_default: false,
                    is_active: info.state == SINK_RUNNING,
                },
                sink,
                port: None,
            });
        }
    }
}

unsafe extern "C" fn success(_: *mut Context, ok: i32, user: *mut c_void) {
    // SAFETY: The caller is waiting synchronously and provides a writable bool.
    unsafe {
        *user.cast::<bool>() = ok != 0;
    }
}

unsafe fn text(value: *const c_char) -> String {
    if value.is_null() {
        return String::new();
    }
    // SAFETY: The caller supplies a live, NUL-terminated PulseAudio string.
    unsafe { CStr::from_ptr(value) }
        .to_string_lossy()
        .into_owned()
}

pub(super) fn list() -> Vec<AudioRouteDevice> {
    Connection::new()
        .and_then(|mut c| c.routes())
        .map(|r| device::normalize(r.into_iter().map(|r| r.device).collect()))
        .unwrap_or_default()
}

pub(super) fn select(id: &str) -> Result<(), AudioRouteError> {
    Connection::new()?.select(id)
}
