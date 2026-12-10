//! Runtime permission queries and requests for Android hosts (`dev.hobel.HobelPermissions`).
//!
//! Android displays one runtime permission dialog at a time, so every Hobel feature and app
//! request shares the host's FIFO queue. Declare every permission you request in
//! `AndroidManifest.xml` (`<uses-permission android:name="..." />`); undeclared permissions
//! resolve to [`PermissionStatus::Restricted`] without prompting.

#![allow(unsafe_code)]

#[cfg(target_os = "android")]
use super::bridge::{self, jni_clear_exception, jni_delete_local_ref, jni_guard, jni_method, to_jstring};
#[cfg(target_os = "android")]
use jni_sys::{JNIEnv, JNI_FALSE, jclass, jint, jlong, jmethodID, jvalue};
#[cfg(target_os = "android")]
use std::collections::HashMap;
#[cfg(target_os = "android")]
use std::ffi::c_void;
#[cfg(target_os = "android")]
use std::sync::atomic::{AtomicI64, Ordering};
#[cfg(target_os = "android")]
use std::sync::{LazyLock, Mutex, PoisonError};

const GRANTED: i32 = 0;
const DENIED: i32 = 1;
const UNDETERMINED: i32 = 2;
const RESTRICTED: i32 = 3;

#[cfg(target_os = "android")]
const MICROPHONE: &str = "android.permission.RECORD_AUDIO";
#[cfg(target_os = "android")]
const CLASS: &std::ffi::CStr = c"dev/hobel/HobelPermissions";

/// Current state of an Android runtime permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PermissionStatus {
    /// The permission is granted.
    Granted,
    /// The person has not yet been prompted, or can still be asked again.
    Undetermined,
    /// The person denied the permission and Android will not show the prompt again.
    Denied,
    /// The permission is undeclared in the manifest, revoked by policy, or no Android `Activity`
    /// is attached.
    Restricted,
    /// Runtime permission queries are not supported in this environment.
    Unsupported,
}

impl PermissionStatus {
    /// Returns `true` when the permission is currently granted.
    pub fn is_granted(self) -> bool {
        matches!(self, Self::Granted)
    }

    pub(crate) fn from_raw(code: i32) -> Self {
        match code {
            GRANTED => Self::Granted,
            DENIED => Self::Denied,
            UNDETERMINED => Self::Undetermined,
            RESTRICTED => Self::Restricted,
            _ => Self::Unsupported,
        }
    }
}

/// Checks whether `permission` is a non-empty Android permission name without embedded NULs.
pub(crate) fn valid_permission_name(permission: &str) -> bool {
    !permission.is_empty() && !permission.contains('\0') && !permission.chars().any(char::is_whitespace)
}

#[cfg(target_os = "android")]
type Reply = Box<dyn FnOnce(jint) + Send>;

#[cfg(target_os = "android")]
struct Bridge {
    class: jclass,
    query: jmethodID,
    request: jmethodID,
}

#[cfg(target_os = "android")]
// SAFETY: JNI global refs and method IDs may be used from any attached thread.
unsafe impl Send for Bridge {}
#[cfg(target_os = "android")]
// SAFETY: `Bridge` is never mutated after `register`, and JNI global refs and method IDs may be
// read from any attached thread at once.
unsafe impl Sync for Bridge {}

#[cfg(target_os = "android")]
static BRIDGE: std::sync::OnceLock<Bridge> = std::sync::OnceLock::new();
#[cfg(target_os = "android")]
static REPLIES: LazyLock<Mutex<HashMap<i64, Reply>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
#[cfg(target_os = "android")]
static NEXT_TOKEN: AtomicI64 = AtomicI64::new(1);

#[cfg(target_os = "android")]
pub(super) fn register(env: *mut JNIEnv) {
    let native = jni_method(c"nativeResult", c"(JI)V", native_result as *const () as *mut c_void);
    // SAFETY: Called from JNI_OnLoad with its attached env; signatures match HobelPermissions.
    let value = unsafe {
        if !bridge::register_natives(env, CLASS, &[native]) { return; }
        let (Some(find), Some(method), Some(global)) = ((**env).FindClass, (**env).GetStaticMethodID, (**env).NewGlobalRef) else { return };
        let class = find(env, CLASS.as_ptr());
        if class.is_null() {
            jni_clear_exception(env);
            return;
        }
        let query = method(env, class, c"query".as_ptr(), c"(Ljava/lang/String;)I".as_ptr());
        jni_clear_exception(env);
        let request = method(env, class, c"request".as_ptr(), c"(Ljava/lang/String;J)Z".as_ptr());
        jni_clear_exception(env);
        let owned = if query.is_null() || request.is_null() { std::ptr::null_mut() } else { global(env, class) };
        jni_delete_local_ref(env, class);
        if owned.is_null() {
            jni_clear_exception(env);
            return;
        }
        Bridge { class: owned, query, request }
    };
    if let Err(extra) = BRIDGE.set(value) {
        // SAFETY: Only the unused global ref is dropped, on the attached JNI_OnLoad thread.
        unsafe { bridge::jni_delete_global_ref(env, extra.class) };
    }
    crate::recorder::set_android_mic_permission(|| query_raw(MICROPHONE), |reply| request_raw(MICROPHONE, reply));
}

#[cfg(target_os = "android")]
pub(super) fn query_raw(permission: &str) -> jint {
    if !valid_permission_name(permission) {
        return RESTRICTED;
    }
    bridge::with_jni_env(|env| {
        let bridge = BRIDGE.get()?;
        // SAFETY: The class and method ID are global, with a local string valid for the call.
        unsafe {
            let call = (**env).CallStaticIntMethodA?;
            let name = to_jstring(env, permission)?;
            let status = call(env, bridge.class, bridge.query, &jvalue { l: name });
            jni_delete_local_ref(env, name);
            (!jni_clear_exception(env)).then_some(status)
        }
    }).flatten().unwrap_or(RESTRICTED)
}

#[cfg(target_os = "android")]
pub(super) fn request_raw(permission: &str, reply: Reply) {
    if !valid_permission_name(permission) {
        reply(RESTRICTED);
        return;
    }
    let token = NEXT_TOKEN.fetch_add(1, Ordering::Relaxed);
    REPLIES.lock().unwrap_or_else(PoisonError::into_inner).insert(token, reply);
    let queued = bridge::with_jni_env(|env| {
        let bridge = BRIDGE.get()?;
        // SAFETY: The class and method ID are global and the arguments match (String, long).
        unsafe {
            let call = (**env).CallStaticBooleanMethodA?;
            let name = to_jstring(env, permission)?;
            let status = call(env, bridge.class, bridge.request, [jvalue { l: name }, jvalue { j: token }].as_ptr());
            jni_delete_local_ref(env, name);
            Some(!jni_clear_exception(env) && status != JNI_FALSE)
        }
    }).flatten().unwrap_or(false);
    if !queued { complete(token, RESTRICTED); }
}

/// Queries the current status of an Android runtime `permission` (for example
/// `"android.permission.POST_NOTIFICATIONS"` or `"android.permission.RECORD_AUDIO"`).
///
/// Never prompts the user. Returns [`PermissionStatus::Restricted`] if `permission` is invalid,
/// not declared in `AndroidManifest.xml`, revoked by policy, or no `Activity` is attached.
#[cfg(target_os = "android")]
pub fn query(permission: &str) -> PermissionStatus {
    PermissionStatus::from_raw(query_raw(permission))
}

/// Requests an Android runtime `permission` through Hobel's shared permission queue and invokes
/// `reply` once with the resulting [`PermissionStatus`].
///
/// Call in response to a user action. Concurrent requests for the same permission coalesce onto
/// the active prompt; different permissions run sequentially. `reply` runs on the Android main
/// thread (or inline if the request cannot be queued).
#[cfg(target_os = "android")]
pub fn request(permission: &str, reply: impl FnOnce(PermissionStatus) + Send + 'static) {
    request_raw(permission, Box::new(move |code| reply(PermissionStatus::from_raw(code))));
}

#[cfg(target_os = "android")]
fn complete(token: jlong, status: jint) {
    let reply = REPLIES.lock().unwrap_or_else(PoisonError::into_inner).remove(&token);
    if let Some(reply) = reply { reply(status); }
}

#[cfg(target_os = "android")]
extern "system" fn native_result(_: *mut JNIEnv, _: jclass, token: jlong, status: jint) {
    jni_guard((), || complete(token, status));
}

#[cfg(test)]
#[path = "permissions_tests.rs"]
mod tests;
