//! Android audio routing via the framework's `AudioManager` and Hobel's AAudio outputs.

#![allow(unsafe_code)]
#![allow(clippy::unwrap_used)] // The JNI specification guarantees these table entries.

use std::collections::BTreeMap;
use std::ffi::{CStr, c_void};
use std::ptr;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock};

use jni_sys::{
    JNI_EDETACHED, JNI_OK, JNI_VERSION_1_6, JNIEnv, JNINativeInterface_, JavaVM, jclass, jint,
    jmethodID, jobject, jvalue,
};

use crate::lock::lock;

use super::{AudioRouteDevice, AudioRouteError, device};

struct Bridge {
    vm: *mut JavaVM,
    manager: jobject,
    get_devices: jmethodID,
}

// SAFETY: The VM and method ID are process-wide; manager is a JNI global reference.
unsafe impl Send for Bridge {}
// SAFETY: Every call uses its own thread-attached JNIEnv.
unsafe impl Sync for Bridge {}

static BRIDGE: OnceLock<Bridge> = OnceLock::new();

static PREFERRED: AtomicI32 = AtomicI32::new(0);
static OUTPUTS: Mutex<BTreeMap<i32, usize>> = Mutex::new(BTreeMap::new());

/// Makes route queries available to native code. Call once from a JNI method that receives an
/// Android `Context` (for example an application's startup callback). No Kotlin bridge is needed.
/// The audio service is held for the life of the process.
///
/// # Safety
/// `env` must be the current thread's valid `JNIEnv*`; `context` must be a live JNI reference to
/// an Android `Context` on that thread. No Java exception may be pending.
pub unsafe fn register_jni(env: *mut c_void, context: *mut c_void) -> bool {
    if BRIDGE.get().is_some() {
        return true;
    }
    if env.is_null() || context.is_null() {
        return false;
    }
    let env = env.cast::<JNIEnv>();
    // SAFETY: The caller supplies a valid JNIEnv and Context; local refs live inside this frame.
    unsafe {
        Env::new(env)
            .and_then(|scope| register(&scope, context.cast()))
            .is_ok()
    }
}

fn register(jni: &Env, context: jobject) -> Result<(), AudioRouteError> {
    let mut vm = ptr::null_mut();
    // SAFETY: jni is attached, and the Context reference is valid for this call.
    unsafe {
        if (jni.api().GetJavaVM.unwrap())(jni.ptr, &mut vm) != JNI_OK || vm.is_null() {
            return Err(AudioRouteError::Unsupported);
        }
        let class = jni.class(context)?;
        let get = jni.method(
            class,
            c"getSystemService",
            c"(Ljava/lang/String;)Ljava/lang/Object;",
        )?;
        let audio = (jni.api().NewStringUTF.unwrap())(jni.ptr, c"audio".as_ptr());
        jni.check()?;
        let manager = jni.object(context, get, &[jvalue { l: audio }])?;
        let class = jni.class(manager)?;
        let get_devices =
            jni.method(class, c"getDevices", c"(I)[Landroid/media/AudioDeviceInfo;")?;
        let manager = (jni.api().NewGlobalRef.unwrap())(jni.ptr, manager);
        jni.check()?;
        if manager.is_null() {
            return Err(AudioRouteError::Unsupported);
        }
        if BRIDGE
            .set(Bridge {
                vm,
                manager,
                get_devices,
            })
            .is_err()
        {
            (jni.api().DeleteGlobalRef.unwrap())(jni.ptr, manager);
        }
        Ok(())
    }
}

struct ThreadEnv {
    ptr: *mut JNIEnv,
    detach: Option<*mut JavaVM>,
}

impl ThreadEnv {
    fn attach(bridge: &Bridge) -> Result<Self, AudioRouteError> {
        let mut ptr = ptr::null_mut();
        // SAFETY: bridge.vm is the live process VM.
        unsafe {
            let api = &**bridge.vm;
            let status = (api.GetEnv.unwrap())(bridge.vm, &mut ptr, JNI_VERSION_1_6);
            if status == JNI_EDETACHED {
                if (api.AttachCurrentThread.unwrap())(bridge.vm, &mut ptr, ptr::null_mut())
                    != JNI_OK
                {
                    return Err(AudioRouteError::Unsupported);
                }
                if ptr.is_null() {
                    (api.DetachCurrentThread.unwrap())(bridge.vm);
                    return Err(AudioRouteError::Unsupported);
                }
                Ok(Self {
                    ptr: ptr.cast(),
                    detach: Some(bridge.vm),
                })
            } else if status == JNI_OK && !ptr.is_null() {
                Ok(Self {
                    ptr: ptr.cast(),
                    detach: None,
                })
            } else {
                Err(AudioRouteError::Unsupported)
            }
        }
    }
}

impl Drop for ThreadEnv {
    fn drop(&mut self) {
        if let Some(vm) = self.detach {
            // SAFETY: This guard is on the thread it attached to the process VM.
            unsafe {
                ((**vm).DetachCurrentThread.unwrap())(vm);
            }
        }
    }
}

struct Env {
    ptr: *mut JNIEnv,
}

impl Env {
    unsafe fn new(ptr: *mut JNIEnv) -> Result<Self, AudioRouteError> {
        // SAFETY: The caller holds an attached JNI environment on this thread.
        unsafe {
            if ((**ptr).PushLocalFrame.unwrap())(ptr, 24) != JNI_OK {
                if ((**ptr).ExceptionCheck.unwrap())(ptr) != 0 {
                    ((**ptr).ExceptionClear.unwrap())(ptr);
                }
                return Err(failure("could not allocate JNI local references"));
            }
        }
        Ok(Self { ptr })
    }

    fn api(&self) -> &JNINativeInterface_ {
        // SAFETY: The environment stays attached for this local frame.
        unsafe { &**self.ptr }
    }

    fn check(&self) -> Result<(), AudioRouteError> {
        // SAFETY: ExceptionCheck and ExceptionClear accept a pending exception.
        unsafe {
            if (self.api().ExceptionCheck.unwrap())(self.ptr) != 0 {
                (self.api().ExceptionClear.unwrap())(self.ptr);
                Err(failure("Android audio manager call failed"))
            } else {
                Ok(())
            }
        }
    }

    unsafe fn class(&self, object: jobject) -> Result<jclass, AudioRouteError> {
        // SAFETY: The caller supplies a non-null, live local or global reference.
        let class = unsafe { (self.api().GetObjectClass.unwrap())(self.ptr, object) };
        self.check()?;
        if class.is_null() {
            Err(AudioRouteError::Unsupported)
        } else {
            Ok(class)
        }
    }

    unsafe fn method(
        &self,
        class: jclass,
        name: &CStr,
        sig: &CStr,
    ) -> Result<jmethodID, AudioRouteError> {
        // SAFETY: The caller supplies a live class and the strings are NUL-terminated.
        let method = unsafe {
            (self.api().GetMethodID.unwrap())(self.ptr, class, name.as_ptr(), sig.as_ptr())
        };
        self.check()?;
        if method.is_null() {
            Err(AudioRouteError::Unsupported)
        } else {
            Ok(method)
        }
    }

    unsafe fn object(
        &self,
        object: jobject,
        method: jmethodID,
        args: &[jvalue],
    ) -> Result<jobject, AudioRouteError> {
        let args = if args.is_empty() {
            ptr::null()
        } else {
            args.as_ptr()
        };
        // SAFETY: The caller supplies the method's receiver, arguments and object return type.
        let result =
            unsafe { (self.api().CallObjectMethodA.unwrap())(self.ptr, object, method, args) };
        self.check()?;
        if result.is_null() {
            Err(AudioRouteError::Unsupported)
        } else {
            Ok(result)
        }
    }

    unsafe fn int(&self, object: jobject, method: jmethodID) -> Result<jint, AudioRouteError> {
        // SAFETY: The caller supplies a valid receiver and a no-argument int method.
        let result =
            unsafe { (self.api().CallIntMethodA.unwrap())(self.ptr, object, method, ptr::null()) };
        self.check()?;
        Ok(result)
    }

    unsafe fn string(&self, object: jobject) -> Result<String, AudioRouteError> {
        // SAFETY: Caller supplies a java.lang.String. JNI lends its UTF-16 data until released.
        unsafe {
            let len = (self.api().GetStringLength.unwrap())(self.ptr, object) as usize;
            self.check()?;
            let data = (self.api().GetStringChars.unwrap())(self.ptr, object, ptr::null_mut());
            self.check()?;
            if data.is_null() {
                return Err(failure("could not read Android output name"));
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(data, len));
            (self.api().ReleaseStringChars.unwrap())(self.ptr, object, data);
            Ok(text)
        }
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        // SAFETY: The frame belongs to this thread. No reference is passed to the enclosing frame.
        unsafe {
            (self.api().PopLocalFrame.unwrap())(self.ptr, ptr::null_mut());
        }
    }
}

fn failure(message: &str) -> AudioRouteError {
    AudioRouteError::Failed(message.into())
}

fn snapshot() -> Result<Vec<AudioRouteDevice>, AudioRouteError> {
    let bridge = BRIDGE.get().ok_or(AudioRouteError::Unsupported)?;
    let thread = ThreadEnv::attach(bridge)?;
    // SAFETY: Methods below are looked up by their SDK signatures. Each loop iteration owns a
    // local frame so listing more devices cannot exhaust a fixed JNI local reference table.
    unsafe {
        let jni = Env::new(thread.ptr)?;
        let devices = jni.object(bridge.manager, bridge.get_devices, &[jvalue { i: 2 }])?; // GET_DEVICES_OUTPUTS
        let count = (jni.api().GetArrayLength.unwrap())(jni.ptr, devices);
        jni.check()?;
        let preferred = preferred();
        let routed: Vec<_> = lock(&OUTPUTS).keys().copied().collect();
        let mut entries = Vec::new();
        for i in 0..count {
            let jni = Env::new(thread.ptr)?;
            let output = (jni.api().GetObjectArrayElement.unwrap())(jni.ptr, devices, i);
            jni.check()?;
            if output.is_null() {
                continue;
            }
            let class = jni.class(output)?;
            let id = jni.int(output, jni.method(class, c"getId", c"()I")?)?;
            let kind = jni.int(output, jni.method(class, c"getType", c"()I")?)?;
            let product = jni.object(
                output,
                jni.method(class, c"getProductName", c"()Ljava/lang/CharSequence;")?,
                &[],
            )?;
            let text = jni.object(
                product,
                jni.method(jni.class(product)?, c"toString", c"()Ljava/lang/String;")?,
                &[],
            )?;
            entries.push(AudioRouteDevice {
                id: id.to_string(),
                name: jni.string(text)?,
                kind: device::android_type(kind),
                // AudioManager does not expose the default media device across Android versions.
                is_default: preferred == Some(id),
                is_active: routed.contains(&id),
            });
        }
        Ok(device::normalize(entries))
    }
}

pub(super) fn list() -> Vec<AudioRouteDevice> {
    snapshot().unwrap_or_default()
}

pub(super) fn select(id: &str) -> Result<(), AudioRouteError> {
    if !snapshot()?.iter().any(|d| d.id == id) {
        return Err(AudioRouteError::NotFound);
    }
    let device = id
        .parse::<i32>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or(AudioRouteError::NotFound)?;
    PREFERRED.store(device, Ordering::Relaxed);
    Ok(())
}

pub(in crate::audio) fn preferred() -> Option<i32> {
    let id = PREFERRED.load(Ordering::Relaxed);
    (id > 0).then_some(id)
}

pub(in crate::audio) fn clear_preferred() {
    PREFERRED.store(0, Ordering::Relaxed);
}

pub(in crate::audio) struct Active(i32);

impl Active {
    pub(in crate::audio) fn new(id: i32) -> Option<Self> {
        if id <= 0 {
            return None;
        }
        *lock(&OUTPUTS).entry(id).or_default() += 1;
        Some(Self(id))
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        let mut outputs = lock(&OUTPUTS);
        if let Some(count) = outputs.get_mut(&self.0) {
            *count -= 1;
            if *count == 0 {
                outputs.remove(&self.0);
            }
        }
    }
}
