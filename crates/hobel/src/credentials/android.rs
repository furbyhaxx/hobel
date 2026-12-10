//! Android Keystore (AES-256-GCM) + app-private `SharedPreferences` credential backend.
//!
//! Plaintext framing (encrypted as one AES-GCM blob by `dev.hobel.HobelCredentials`):
//! `version(u8 = 1) || account_len(u32 BE) || account_utf8 || secret_bytes`.

#[cfg(target_os = "android")]
use jni_sys::{JNIEnv, jclass, jmethodID, jobject, jobjectArray, jvalue};
#[cfg(target_os = "android")]
use std::sync::OnceLock;
use zeroize::Zeroizing;

use super::{Credential, CredentialError};

const PAYLOAD_VERSION: u8 = 1;
const HEADER_LEN: usize = 1 + 4;
// Guard against absurdly large payloads in SharedPreferences (matches Android's practical limits).
pub(super) const MAX_SECRET_BYTES: usize = 64 * 1024;
pub(super) const MAX_NAME_BYTES: usize = 4 * 1024;

pub(super) fn encode_payload(
    service: &str,
    account: &str,
    secret: &[u8],
) -> Result<Zeroizing<Vec<u8>>, CredentialError> {
    if service.len() > MAX_NAME_BYTES || account.len() > MAX_NAME_BYTES || secret.len() > MAX_SECRET_BYTES {
        return Err(CredentialError::Invalid);
    }
    let account_bytes = account.as_bytes();
    let account_len = u32::try_from(account_bytes.len()).map_err(|_| CredentialError::Invalid)?;
    let mut buf = Zeroizing::new(Vec::with_capacity(HEADER_LEN + account_bytes.len() + secret.len()));
    buf.push(PAYLOAD_VERSION);
    buf.extend_from_slice(&account_len.to_be_bytes());
    buf.extend_from_slice(account_bytes);
    buf.extend_from_slice(secret);
    Ok(buf)
}

pub(super) fn decode_payload(raw: &[u8]) -> Result<Credential, CredentialError> {
    if raw.len() < HEADER_LEN || raw[0] != PAYLOAD_VERSION {
        return Err(CredentialError::Failed("corrupt Android credential payload".into()));
    }
    let account_len = u32::from_be_bytes([raw[1], raw[2], raw[3], raw[4]]) as usize;
    let body = &raw[HEADER_LEN..];
    if account_len > body.len() {
        return Err(CredentialError::Failed("truncated Android credential payload".into()));
    }
    let account = std::str::from_utf8(&body[..account_len])
        .map_err(|_| CredentialError::Failed("invalid UTF-8 in Android credential account".into()))?
        .to_owned();
    let secret = Zeroizing::new(body[account_len..].to_vec());
    Ok(Credential::from_zeroizing(account, secret))
}

#[cfg(target_os = "android")]
#[allow(unsafe_code)]
mod jni {
    use super::*;
    use crate::platform::android::bridge::{
        self, from_jbyte_array, from_jstring, jni_clear_exception, jni_delete_global_ref,
        jni_delete_local_ref, to_jbyte_array, to_jstring,
    };

    const CLASS: &std::ffi::CStr = c"dev/hobel/HobelCredentials";

    struct Bridge {
        class: jclass,
        write: jmethodID,
        read: jmethodID,
        delete: jmethodID,
    }

    // SAFETY: JNI global refs and static method IDs are valid across all attached threads.
    unsafe impl Send for Bridge {}
    // SAFETY: `Bridge` is immutable after initialization and accessed via thread-attached `JNIEnv*`.
    unsafe impl Sync for Bridge {}

    static BRIDGE: OnceLock<Bridge> = OnceLock::new();

    pub(crate) fn register(env: *mut JNIEnv) {
        if BRIDGE.get().is_some() {
            return;
        }
        // SAFETY: Called from `JNI_OnLoad` with its attached `JNIEnv*`.
        let value = unsafe {
            let (Some(find), Some(method), Some(global)) =
                ((**env).FindClass, (**env).GetStaticMethodID, (**env).NewGlobalRef)
            else {
                return;
            };
            let cls = find(env, CLASS.as_ptr());
            if cls.is_null() {
                jni_clear_exception(env);
                return;
            }
            let write = method(
                env,
                cls,
                c"write".as_ptr(),
                c"(Ljava/lang/String;[B)Ljava/lang/String;".as_ptr(),
            );
            jni_clear_exception(env);
            let read = method(
                env,
                cls,
                c"read".as_ptr(),
                c"(Ljava/lang/String;)[Ljava/lang/Object;".as_ptr(),
            );
            jni_clear_exception(env);
            let delete = method(
                env,
                cls,
                c"delete".as_ptr(),
                c"(Ljava/lang/String;)Ljava/lang/String;".as_ptr(),
            );
            jni_clear_exception(env);
            let owned = if write.is_null() || read.is_null() || delete.is_null() {
                std::ptr::null_mut()
            } else {
                global(env, cls)
            };
            jni_delete_local_ref(env, cls);
            if owned.is_null() {
                jni_clear_exception(env);
                return;
            }
            Bridge { class: owned, write, read, delete }
        };
        if let Err(extra) = BRIDGE.set(value) {
            // SAFETY: Drops only the unused global ref on the attached `JNI_OnLoad` thread.
            unsafe { jni_delete_global_ref(env, extra.class) };
        }
    }

    pub(super) fn write(service: &str, account: &str, secret: &[u8]) -> Result<(), CredentialError> {
        let payload = encode_payload(service, account, secret)?;
        let Some(bridge) = BRIDGE.get() else {
            return Err(CredentialError::Failed("Android credentials bridge not registered".into()));
        };
        bridge::with_jni_env(|env| {
            // SAFETY: `env` is attached to the current thread and `bridge` holds process-wide handles.
            unsafe {
                let Some(call) = (**env).CallStaticObjectMethodA else {
                    return Err(CredentialError::Failed("JNI CallStaticObjectMethodA unavailable".into()));
                };
                let Some(jservice) = to_jstring(env, service) else {
                    return Err(CredentialError::Failed("failed to encode service name".into()));
                };
                let Some(jpayload) = to_jbyte_array(env, &payload) else {
                    jni_delete_local_ref(env, jservice);
                    return Err(CredentialError::Failed("failed to allocate credential buffer".into()));
                };
                let args = [jvalue { l: jservice }, jvalue { l: jpayload }];
                let ret = call(env, bridge.class, bridge.write, args.as_ptr());
                jni_delete_local_ref(env, jpayload);
                jni_delete_local_ref(env, jservice);
                if jni_clear_exception(env) {
                    return Err(CredentialError::Failed("Android credentials write threw an exception".into()));
                }
                if ret.is_null() {
                    return Ok(());
                }
                let msg = from_jstring(env, ret).unwrap_or_else(|| "Android credentials write failed".into());
                jni_delete_local_ref(env, ret);
                Err(CredentialError::Failed(msg))
            }
        })
        .unwrap_or_else(|| Err(CredentialError::Failed("Android JNI unavailable".into())))
    }

    pub(super) fn read(service: &str) -> Result<Option<Credential>, CredentialError> {
        if service.len() > MAX_NAME_BYTES {
            return Err(CredentialError::Invalid);
        }
        let Some(bridge) = BRIDGE.get() else {
            return Err(CredentialError::Failed("Android credentials bridge not registered".into()));
        };
        bridge::with_jni_env(|env| {
            // SAFETY: `env` is attached to the current thread and `bridge` holds process-wide handles.
            unsafe {
                let (Some(call), Some(get_len), Some(get_elem)) = (
                    (**env).CallStaticObjectMethodA,
                    (**env).GetArrayLength,
                    (**env).GetObjectArrayElement,
                ) else {
                    return Err(CredentialError::Failed("JNI array helpers unavailable".into()));
                };
                let Some(jservice) = to_jstring(env, service) else {
                    return Err(CredentialError::Failed("failed to encode service name".into()));
                };
                let arg = jvalue { l: jservice };
                let arr: jobjectArray = call(env, bridge.class, bridge.read, &arg);
                jni_delete_local_ref(env, jservice);
                if jni_clear_exception(env) {
                    return Err(CredentialError::Failed("Android credentials read threw an exception".into()));
                }
                if arr.is_null() {
                    return Ok(None);
                }
                let len = get_len(env, arr);
                if jni_clear_exception(env) || len < 2 {
                    jni_delete_local_ref(env, arr);
                    return Err(CredentialError::Failed("malformed Android credentials response".into()));
                }
                let bytes_obj: jobject = get_elem(env, arr, 0);
                if jni_clear_exception(env) {
                    jni_delete_local_ref(env, arr);
                    return Err(CredentialError::Failed("failed reading Android credential bytes".into()));
                }
                let err_obj: jobject = get_elem(env, arr, 1);
                if jni_clear_exception(env) {
                    jni_delete_local_ref(env, bytes_obj);
                    jni_delete_local_ref(env, arr);
                    return Err(CredentialError::Failed("failed reading Android credential error".into()));
                }
                let raw = Zeroizing::new(from_jbyte_array(env, bytes_obj).unwrap_or_default());
                let has_bytes = !bytes_obj.is_null();
                let err_msg = from_jstring(env, err_obj);
                jni_delete_local_ref(env, bytes_obj);
                jni_delete_local_ref(env, err_obj);
                jni_delete_local_ref(env, arr);
                if let Some(msg) = err_msg {
                    return Err(CredentialError::Failed(msg));
                }
                if !has_bytes {
                    return Ok(None);
                }
                decode_payload(&raw).map(Some)
            }
        })
        .unwrap_or_else(|| Err(CredentialError::Failed("Android JNI unavailable".into())))
    }

    pub(super) fn delete(service: &str) -> Result<(), CredentialError> {
        if service.len() > MAX_NAME_BYTES {
            return Err(CredentialError::Invalid);
        }
        let Some(bridge) = BRIDGE.get() else {
            return Err(CredentialError::Failed("Android credentials bridge not registered".into()));
        };
        bridge::with_jni_env(|env| {
            // SAFETY: `env` is attached to the current thread and `bridge` holds process-wide handles.
            unsafe {
                let Some(call) = (**env).CallStaticObjectMethodA else {
                    return Err(CredentialError::Failed("JNI CallStaticObjectMethodA unavailable".into()));
                };
                let Some(jservice) = to_jstring(env, service) else {
                    return Err(CredentialError::Failed("failed to encode service name".into()));
                };
                let arg = jvalue { l: jservice };
                let ret = call(env, bridge.class, bridge.delete, &arg);
                jni_delete_local_ref(env, jservice);
                if jni_clear_exception(env) {
                    return Err(CredentialError::Failed("Android credentials delete threw an exception".into()));
                }
                if ret.is_null() {
                    return Ok(());
                }
                let msg = from_jstring(env, ret).unwrap_or_else(|| "Android credentials delete failed".into());
                jni_delete_local_ref(env, ret);
                Err(CredentialError::Failed(msg))
            }
        })
        .unwrap_or_else(|| Err(CredentialError::Failed("Android JNI unavailable".into())))
    }
}

#[cfg(target_os = "android")]
pub(crate) use jni::register;

#[cfg(target_os = "android")]
pub(super) fn write(service: &str, account: &str, secret: &[u8]) -> Result<(), CredentialError> {
    jni::write(service, account, secret)
}

#[cfg(target_os = "android")]
pub(super) fn read(service: &str) -> Result<Option<Credential>, CredentialError> {
    jni::read(service)
}

#[cfg(target_os = "android")]
pub(super) fn delete(service: &str) -> Result<(), CredentialError> {
    jni::delete(service)
}
