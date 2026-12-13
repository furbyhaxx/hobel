//! Named Android services use a shared ticket transport, separate serial workers and owned replies.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};

use jni_sys::{JNIEnv, jclass, jint, jlong, jmethodID, jstring, jvalue};
use serde_json::Value;

use super::{
    LocalFrame, from_jstring, jni_clear_exception, jni_delete_global_ref, jni_guard, jni_method,
    register_natives, to_jstring, with_jni_env,
};
use crate::sync::lock_unpoisoned;

struct Dispatcher {
    class: jclass,
    submit: jmethodID,
}

// SAFETY: The class is a global reference. No thread-local JNIEnv is retained.
unsafe impl Send for Dispatcher {}
// SAFETY: The class and method descriptor are immutable for the lifetime of the VM.
unsafe impl Sync for Dispatcher {}

type Reply = Box<dyn FnOnce(Result<Value, String>) + Send>;
static DISPATCHER: OnceLock<Dispatcher> = OnceLock::new();
static NEXT: AtomicI64 = AtomicI64::new(1);
static REPLIES: LazyLock<Mutex<HashMap<i64, Reply>>> = LazyLock::new(Mutex::default);

pub(in crate::platform::android) fn register(env: *mut JNIEnv) {
    let methods = [
        jni_method(
            c"nativeAlarmChanged",
            c"()V",
            alarm_changed as *const () as *mut _,
        ),
        jni_method(
            c"nativeReply",
            c"(JILjava/lang/String;)V",
            complete as *const () as *mut _,
        ),
    ];
    let name = c"dev/hobel/HobelRequests";
    // SAFETY: JNI_OnLoad gives this thread a live environment. Descriptors match HobelRequests.
    unsafe {
        if !register_natives(env, name, &methods) {
            return;
        }
        let Some(_frame) = LocalFrame::new(env, 4) else {
            return;
        };
        let (Some(find), Some(get), Some(global)) = (
            (**env).FindClass,
            (**env).GetStaticMethodID,
            (**env).NewGlobalRef,
        ) else {
            return;
        };
        let local = find(env, name.as_ptr());
        if jni_clear_exception(env) || local.is_null() {
            return;
        }
        let submit = get(
            env,
            local,
            c"submit".as_ptr(),
            c"(JLjava/lang/String;Ljava/lang/String;Z)Z".as_ptr(),
        );
        if jni_clear_exception(env) || submit.is_null() {
            return;
        }
        let class = global(env, local);
        if jni_clear_exception(env) || class.is_null() {
            return;
        }
        if let Err(duplicate) = DISPATCHER.set(Dispatcher { class, submit }) {
            jni_delete_global_ref(env, duplicate.class);
        }
    }
}

fn finish(ticket: i64, result: Result<Value, String>) {
    let reply = lock_unpoisoned(&REPLIES).remove(&ticket);
    if let Some(reply) = reply {
        reply(result);
    }
}

pub(crate) fn send(feature: &str, request: Value, reply: Reply) {
    let Some(dispatcher) = DISPATCHER.get() else {
        return reply(Err("Unsupported".into()));
    };
    let ticket = NEXT.fetch_add(1, Ordering::Relaxed);
    let replace = feature == "shortcuts" && request["op"] == "publish";
    let payload = request.to_string();
    lock_unpoisoned(&REPLIES).insert(ticket, reply);
    let accepted = with_jni_env(|env| {
        // SAFETY: All locals belong to this thread's bounded frame. The cached method takes
        // (ticket, feature, JSON object, coalesce) and never retains native pointers.
        unsafe {
            let _frame = LocalFrame::new(env, 4)?;
            let args = [
                jvalue { j: ticket },
                jvalue {
                    l: to_jstring(env, feature)?,
                },
                jvalue {
                    l: to_jstring(env, &payload)?,
                },
                jvalue { z: replace.into() },
            ];
            let ok = ((**env).CallStaticBooleanMethodA?)(
                env,
                dispatcher.class,
                dispatcher.submit,
                args.as_ptr(),
            );
            (!jni_clear_exception(env)).then_some(ok != 0)
        }
    })
    .flatten();
    match accepted {
        Some(true) => (),
        Some(false) => finish(ticket, Err("Busy".into())),
        None => finish(ticket, Err("Failed".into())),
    }
}

unsafe extern "system" fn alarm_changed(_: *mut JNIEnv, _: jclass) {
    jni_guard((), crate::alarms::changed);
}

unsafe extern "system" fn complete(
    env: *mut JNIEnv,
    _: jclass,
    ticket: jlong,
    status: jint,
    data: jstring,
) {
    jni_guard((), || {
        let result = match status {
            // SAFETY: ART provides the string and environment for this callback only.
            0 => unsafe { from_jstring(env, data) }
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .filter(Value::is_object)
                .ok_or_else(|| "Failed".to_owned()),
            1 => Err("Unsupported".into()),
            2 => Err("Superseded".into()),
            _ => Err("Failed".into()),
        };
        finish(ticket, result);
    });
}
