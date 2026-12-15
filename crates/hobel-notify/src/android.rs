//! JNI bridge to the Android notification service hosted by `dev.hobel.HobelNotify`.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use jni::errors::{Error, JniError, Result};
use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JObjectArray, JString, JValue};
use jni::sys::{jint, jlong};
use jni::{JNIEnv, JavaVM, NativeMethod};

use crate::android_payload::{buttons, channel, decode_click, encode_info, notification_id, pending_key};
use crate::{Notification, Permission, caught, deliver};

struct Bridge {
    vm: JavaVM,
    class: GlobalRef,
}

static BRIDGE: OnceLock<Bridge> = OnceLock::new();
static CHANNEL_NAME: Mutex<Option<String>> = Mutex::new(None);

type Callback = Box<dyn FnOnce(Permission) + Send>;

enum PermissionRequest {
    Idle,
    Waiting { ticket: i64, callbacks: Vec<Callback> },
}

static REQUEST: Mutex<PermissionRequest> = Mutex::new(PermissionRequest::Idle);
static NEXT_TICKET: AtomicI64 = AtomicI64::new(1);

/// Binds the Kotlin notification helper to the JVM loading the app's native library.
///
/// # Safety
/// `env` must point to the live JNI environment for this thread during `JNI_OnLoad`.
#[doc(hidden)]
pub unsafe fn register_jni(env: *mut jni::sys::JNIEnv) -> bool {
    // SAFETY: the caller supplies this thread's live JNI environment.
    let Ok(mut env) = (unsafe { JNIEnv::from_raw(env) }) else {
        return false;
    };
    let result = env.with_local_frame(8, |env| {
        let class = env.find_class("dev/hobel/HobelNotify")?;
        let bridge = Bridge { vm: env.get_java_vm()?, class: env.new_global_ref(&class)? };
        env.register_native_methods(
            &class,
            &[
                NativeMethod {
                    name: "nativeClick".into(),
                    sig: "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;)V".into(),
                    fn_ptr: native_click as *const () as *mut c_void,
                },
                NativeMethod {
                    name: "nativePermissionResult".into(),
                    sig: "(JI)V".into(),
                    fn_ptr: native_permission_result as *const () as *mut c_void,
                },
                NativeMethod {
                    name: "nativePushStatus".into(),
                    sig: "(ILjava/lang/String;)V".into(),
                    fn_ptr: native_push_status as *const () as *mut c_void,
                },
                NativeMethod {
                    name: "nativePushMessage".into(),
                    sig: "(Ljava/lang/String;[B)V".into(),
                    fn_ptr: native_push_message as *const () as *mut c_void,
                },
            ],
        )?;
        let _ = BRIDGE.set(bridge);
        Ok(())
    });
    report(&env, "register notifications", result).is_some()
}

fn report<T>(env: &JNIEnv<'_>, operation: &str, result: Result<T>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            if matches!(error, Error::JavaException) {
                let _ = env.exception_clear();
            }
            eprintln!("hobel-notify: {operation} failed: {error}");
            None
        }
    }
}

fn with_bridge<T>(
    operation: &str,
    f: impl FnOnce(&mut JNIEnv<'_>, &GlobalRef) -> Result<T>,
) -> Option<T> {
    let bridge = BRIDGE.get()?;
    let mut env = match bridge.vm.attach_current_thread() {
        Ok(env) => env,
        Err(error) => {
            eprintln!("hobel-notify: cannot attach to JVM: {error}");
            return None;
        }
    };
    let result = env.with_local_frame(16, |env| f(env, &bridge.class));
    report(&env, operation, result)
}

pub(crate) fn register(name: &str) {
    *CHANNEL_NAME.lock().unwrap_or_else(PoisonError::into_inner) =
        (!name.is_empty()).then(|| name.to_owned());
}

pub(crate) fn available() -> bool {
    with_bridge("check availability", |env, class| {
        env.call_static_method(class, "available", "()Z", &[])?.z()
    })
    .unwrap_or(false)
}

fn permission_from_status(status: jint) -> Permission {
    match status {
        1 => Permission::Denied,
        2 => Permission::Allowed,
        _ => Permission::Unavailable,
    }
}

pub(crate) fn permission() -> Permission {
    with_bridge("read notification permission", |env, class| {
        env.call_static_method(class, "permission", "()I", &[])?.i()
    })
    .map_or(Permission::Unavailable, permission_from_status)
}

pub(crate) fn request_permission(cb: impl FnOnce(Permission) + Send + 'static) {
    let ticket = {
        let mut state = REQUEST.lock().unwrap_or_else(PoisonError::into_inner);
        if let PermissionRequest::Waiting { callbacks, .. } = &mut *state {
            callbacks.push(Box::new(cb));
            return;
        }
        let ticket = NEXT_TICKET.fetch_add(1, Ordering::Relaxed);
        *state = PermissionRequest::Waiting { ticket, callbacks: vec![Box::new(cb)] };
        ticket
    };
    let requested = with_bridge("request notification permission", |env, class| {
        env.call_static_method(class, "requestPermission", "(J)Z", &[JValue::Long(ticket)])?.z()
    });
    if requested != Some(true) {
        complete_request(ticket, Permission::Unavailable);
    }
}

fn complete_request(ticket: i64, permission: Permission) {
    let callbacks = {
        let mut state = REQUEST.lock().unwrap_or_else(PoisonError::into_inner);
        let PermissionRequest::Waiting { ticket: pending, callbacks } = &mut *state else {
            return;
        };
        if ticket != *pending {
            return;
        }
        let callbacks = std::mem::take(callbacks);
        *state = PermissionRequest::Idle;
        callbacks
    };
    for cb in callbacks {
        caught("a permission callback", (), || cb(permission));
    }
}

fn string_array<'local, 's>(
    env: &mut JNIEnv<'local>,
    values: impl Iterator<Item = &'s str> + Clone,
) -> Result<JObjectArray<'local>> {
    let len = jint::try_from(values.clone().count()).map_err(|_| Error::JniCall(JniError::InvalidArguments))?;
    let array = env.new_object_array(len, "java/lang/String", JObject::null())?;
    for (index, value) in (0..len).zip(values) {
        let value = env.auto_local(env.new_string(value)?);
        env.set_object_array_element(&array, index, &*value)?;
    }
    Ok(array)
}

pub(crate) fn post(n: &Notification) -> bool {
    with_bridge("post notification", |env, class| {
        let id = env.new_string(&n.id)?;
        let title = env.new_string(&n.title)?;
        let body = env.new_string(&n.body)?;
        let channel = env.new_string(channel(n.sound))?;
        let name = {
            let name = CHANNEL_NAME.lock().unwrap_or_else(PoisonError::into_inner);
            match name.as_deref() {
                Some(name) => env.new_string(name)?,
                None => JString::default(),
            }
        };
        let info = string_array(env, encode_info(n))?;
        let body_key = env.new_string(pending_key(&n.id, 0))?;
        let buttons = buttons(n)
            .enumerate()
            .map(|(i, (action, label))| (pending_key(&n.id, i + 1), action, label))
            .collect::<Vec<_>>();
        let buttons = buttons.iter().flat_map(|(key, action, label)| [key.as_str(), *action, *label]);
        let buttons = string_array(env, buttons)?;
        env.call_static_method(
            class,
            "post",
            "(Ljava/lang/String;ILjava/lang/String;Ljava/lang/String;ZLjava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;)Z",
            &[
                JValue::Object(&id),
                JValue::Int(notification_id(&n.id)),
                JValue::Object(&title),
                JValue::Object(&body),
                JValue::Bool(n.sound.into()),
                JValue::Object(&channel),
                JValue::Object(&name),
                JValue::Object(&info),
                JValue::Object(&body_key),
                JValue::Object(&buttons),
            ],
        )?
        .z()
    })
    .unwrap_or(false)
}

pub(crate) fn remove(ids: &[&str]) {
    with_bridge("remove notifications", |env, class| {
        for id in ids {
            let tag = env.auto_local(env.new_string(id)?);
            env.call_static_method(
                class,
                "remove",
                "(Ljava/lang/String;I)V",
                &[JValue::Object(tag.as_ref()), JValue::Int(notification_id(id))],
            )?;
        }
        Ok(())
    });
}

extern "system" fn native_click(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: JString<'_>,
    action: JString<'_>,
    info: JObjectArray<'_>,
) {
    caught("an Android notification click", (), || {
        let decoded = (|| -> Result<_> {
            let id = env.get_string(&id)?.into();
            let action = if action.is_null() { None } else { Some(env.get_string(&action)?.into()) };
            let len = env.get_array_length(&info)?;
            let mut values = Vec::with_capacity(len as usize);
            for index in 0..len {
                let value = env.get_object_array_element(&info, index)?;
                let value = env.auto_local(JString::from(value));
                values.push(env.get_string(value.as_ref())?.into());
            }
            Ok(decode_click(id, action, values))
        })();
        if let Some(click) = report(&env, "decode notification click", decoded).flatten() {
            deliver(click);
        }
    });
}

extern "system" fn native_permission_result(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    ticket: jlong,
    status: jint,
) {
    caught("an Android notification permission result", (), || {
        complete_request(ticket, permission_from_status(status));
    });
}

pub(crate) fn unified_push(
    distributor: Option<&str>,
    vapid: Option<&str>,
) -> std::result::Result<(), crate::PushError> {
    let queued = with_bridge("request UnifiedPush", |env, class| {
        let package = distributor
            .map(|s| env.new_string(s))
            .transpose()?
            .unwrap_or_default();
        let key = vapid
            .map(|s| env.new_string(s))
            .transpose()?
            .unwrap_or_default();
        env.call_static_method(
            class,
            "unifiedPush",
            "(Ljava/lang/String;Ljava/lang/String;)Z",
            &[JValue::Object(&package), JValue::Object(&key)],
        )?
        .z()
    });
    if queued == Some(true) {
        Ok(())
    } else {
        Err(crate::PushError::Failed(
            "UnifiedPush host unavailable".into(),
        ))
    }
}

extern "system" fn native_push_status(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    code: jint,
    value: JString<'_>,
) {
    caught("an Android push status", (), || {
        let decoded = env.get_string(&value).map(String::from);
        if let Some(status) = report(&env, "decode push status", decoded)
            .and_then(|value| crate::push::android_status(code, value))
        {
            crate::push::receive_android_status(status);
        }
    });
}

extern "system" fn native_push_message(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: JString<'_>,
    payload: JByteArray<'_>,
) {
    caught("an Android push message", (), || {
        let decoded = (|| -> Result<_> {
            Ok(crate::PushMessage {
                id: if id.is_null() {
                    None
                } else {
                    Some(env.get_string(&id)?.into())
                },
                payload: env.convert_byte_array(&payload)?,
                ..Default::default()
            })
        })();
        if let Some(message) = report(&env, "decode push message", decoded) {
            crate::deliver_push_message(message);
        }
    });
}
