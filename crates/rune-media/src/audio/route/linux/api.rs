use std::ffi::{c_char, c_void};
use std::sync::OnceLock;

use crate::audio::linux::{PaSampleSpec, dlopen_library, dlsym_fn};

pub(super) enum Mainloop {}
pub(super) enum MainloopApi {}
pub(super) enum Context {}
pub(super) enum Operation {}

#[repr(C)]
struct ChannelMap {
    channels: u8,
    positions: [i32; 32],
}

#[repr(C)]
struct Volume {
    channels: u8,
    values: [u32; 32],
}

#[repr(C)]
pub(super) struct PortInfo {
    pub(super) name: *const c_char,
    pub(super) description: *const c_char,
    priority: u32,
    pub(super) available: i32,
}

#[repr(C)]
pub(super) struct SinkInfo {
    pub(super) name: *const c_char,
    index: u32,
    pub(super) description: *const c_char,
    sample_spec: PaSampleSpec,
    channel_map: ChannelMap,
    owner_module: u32,
    volume: Volume,
    mute: i32,
    monitor_source: u32,
    monitor_source_name: *const c_char,
    latency: u64,
    driver: *const c_char,
    flags: u32,
    proplist: *mut c_void,
    configured_latency: u64,
    base_volume: u32,
    pub(super) state: i32,
    n_volume_steps: u32,
    card: u32,
    pub(super) n_ports: u32,
    pub(super) ports: *const *const PortInfo,
    pub(super) active_port: *const PortInfo,
}

#[repr(C)]
pub(super) struct ServerInfo {
    user_name: *const c_char,
    host_name: *const c_char,
    server_version: *const c_char,
    server_name: *const c_char,
    sample_spec: PaSampleSpec,
    pub(super) default_sink: *const c_char,
}

type ServerCallback = Option<unsafe extern "C" fn(*mut Context, *const ServerInfo, *mut c_void)>;
type SinkCallback = Option<unsafe extern "C" fn(*mut Context, *const SinkInfo, i32, *mut c_void)>;
type SuccessCallback = Option<unsafe extern "C" fn(*mut Context, i32, *mut c_void)>;

macro_rules! api {
    ($($field:ident: fn($($arg:ty),*) $(-> $ret:ty)? = $name:literal),+ $(,)?) => {
        pub(super) struct Api { $(pub(super) $field: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)+ }

        fn load() -> Option<Api> {
            let handle = dlopen_library(c"libpulse.so.0").ok()?;
            // SAFETY: The signatures and struct prefixes match libpulse's public C headers.
            unsafe { Some(Api { $($field: dlsym_fn(handle, $name).ok()?,)+ }) }
        }
    }
}

api! {
    mainloop_new: fn() -> *mut Mainloop = c"pa_mainloop_new",
    mainloop_free: fn(*mut Mainloop) = c"pa_mainloop_free",
    mainloop_api: fn(*mut Mainloop) -> *mut MainloopApi = c"pa_mainloop_get_api",
    iterate: fn(*mut Mainloop, i32, *mut i32) -> i32 = c"pa_mainloop_iterate",
    context_new: fn(*mut MainloopApi, *const c_char) -> *mut Context = c"pa_context_new",
    context_unref: fn(*mut Context) = c"pa_context_unref",
    connect: fn(*mut Context, *const c_char, u32, *const c_void) -> i32 = c"pa_context_connect",
    disconnect: fn(*mut Context) = c"pa_context_disconnect",
    context_state: fn(*const Context) -> i32 = c"pa_context_get_state",
    errno: fn(*const Context) -> i32 = c"pa_context_errno",
    strerror: fn(i32) -> *const c_char = c"pa_strerror",
    operation_state: fn(*const Operation) -> i32 = c"pa_operation_get_state",
    operation_cancel: fn(*mut Operation) = c"pa_operation_cancel",
    operation_unref: fn(*mut Operation) = c"pa_operation_unref",
    server_info: fn(*mut Context, ServerCallback, *mut c_void) -> *mut Operation = c"pa_context_get_server_info",
    sink_info: fn(*mut Context, SinkCallback, *mut c_void) -> *mut Operation = c"pa_context_get_sink_info_list",
    set_default: fn(*mut Context, *const c_char, SuccessCallback, *mut c_void) -> *mut Operation = c"pa_context_set_default_sink",
    set_port: fn(*mut Context, *const c_char, *const c_char, SuccessCallback, *mut c_void) -> *mut Operation = c"pa_context_set_sink_port_by_name",
}

pub(super) fn get() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(load).as_ref()
}
