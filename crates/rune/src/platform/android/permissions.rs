//! Rust side of the Android host's shared runtime permission queue.

#![allow(unsafe_code)]

use super::bridge::{self, jni_clear_exception, jni_delete_local_ref, jni_guard, jni_method, to_jstring};
use jni_sys::{JNIEnv, JNI_FALSE, jclass, jint, jlong, jmethodID, jvalue};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};

const RESTRICTED: jint = 3;
const MICROPHONE: &str = "android.permission.RECORD_AUDIO";
const CLASS: &std::ffi::CStr = c"dev/rune/RunePermissions";

type Reply = Box<dyn FnOnce(jint) + Send>;

struct Bridge {
    class: jclass,
    query: jmethodID,
    request: jmethodID,
}

// SAFETY: JNI global refs and method IDs may be used from any attached thread.
unsafe impl Send for Bridge {}
// SAFETY: `Bridge` is never mutated after `register`, and JNI global refs and method IDs may be
// read from any attached thread at once.
unsafe impl Sync for Bridge {}

static BRIDGE: std::sync::OnceLock<Bridge> = std::sync::OnceLock::new();
static REPLIES: LazyLock<Mutex<HashMap<i64, Reply>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_TOKEN: AtomicI64 = AtomicI64::new(1);

pub(super) fn register(env: *mut JNIEnv) {
    let native = jni_method(c"nativeResult", c"(JI)V", native_result as *const () as *mut c_void);
    // SAFETY: Called from JNI_OnLoad with its attached env; signatures match RunePermissions.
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
    crate::recorder::set_android_mic_permission(|| query(MICROPHONE), |reply| request(MICROPHONE, reply));
}

pub(super) fn query(permission: &str) -> jint {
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

pub(super) fn request(permission: &str, reply: Reply) {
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

fn complete(token: jlong, status: jint) {
    let reply = REPLIES.lock().unwrap_or_else(PoisonError::into_inner).remove(&token);
    if let Some(reply) = reply { reply(status); }
}

extern "system" fn native_result(_: *mut JNIEnv, _: jclass, token: jlong, status: jint) {
    jni_guard((), || complete(token, status));
}
