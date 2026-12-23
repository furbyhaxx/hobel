use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, c_void};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI64, Ordering};

use jni_sys::{
    JNI_FALSE, JNI_TRUE, JNIEnv, JNINativeMethod, jclass, jdouble, jfloat, jint, jlong, jmethodID,
    jstring, jvalue,
};

use super::{
    from_jstring, jni_clear_exception, jni_delete_global_ref, jni_delete_local_ref, jni_guard,
    jni_method, register_natives, with_jni_env,
};
use crate::{
    CameraFacing, CaptureOptions, CaptureResult, FileHandle, FileHandleProvider, LocationAccuracy,
    LocationResult,
};

struct Launcher {
    class: jclass,
    method: jmethodID,
}

// SAFETY: Both handles are immutable, valid process-wide JNI handles.
unsafe impl Send for Launcher {}
// SAFETY: Both handles are immutable, valid process-wide JNI handles.
unsafe impl Sync for Launcher {}

static CAMERA: OnceLock<Launcher> = OnceLock::new();
static LOCATION: OnceLock<Launcher> = OnceLock::new();
static NEXT_ID: AtomicI64 = AtomicI64::new(1);

type Replies<T> = RefCell<HashMap<jlong, Box<dyn FnOnce(T)>>>;

thread_local! {
    static CAPTURE_REPLIES: Replies<CaptureResult> = RefCell::default();
    static LOCATION_REPLIES: Replies<LocationResult> = RefCell::default();
}

pub(in crate::platform::android) fn register(env: *mut JNIEnv) {
    let capture = jni_method(
        c"nativeCaptureResult",
        c"(JILjava/lang/String;)V",
        native_capture_result as *const () as *mut c_void,
    );
    let location = jni_method(
        c"nativeLocationResult",
        c"(JIDDFDJLjava/lang/String;)V",
        native_location_result as *const () as *mut c_void,
    );
    // SAFETY: JNI_OnLoad supplied an attached env; the descriptors match the Kotlin objects.
    unsafe {
        register_launcher(env, &CAMERA, c"dev/hobel/HobelCapture", c"(JZ)Z", capture);
        register_launcher(
            env,
            &LOCATION,
            c"dev/hobel/HobelLocation",
            c"(JZJ)Z",
            location,
        );
    }
}

unsafe fn register_launcher(
    env: *mut JNIEnv,
    launcher: &OnceLock<Launcher>,
    class: &'static CStr,
    sig: &CStr,
    native: JNINativeMethod,
) {
    // SAFETY: The environment and native signatures are supplied by register.
    unsafe {
        if !register_natives(env, class, &[native]) {
            return;
        }
        let (Some(find), Some(get), Some(global)) = (
            (**env).FindClass,
            (**env).GetStaticMethodID,
            (**env).NewGlobalRef,
        ) else {
            return;
        };
        let local = find(env, class.as_ptr());
        if jni_clear_exception(env) || local.is_null() {
            return;
        }
        let method = get(env, local, c"start".as_ptr(), sig.as_ptr());
        let class = if !jni_clear_exception(env) && !method.is_null() {
            global(env, local)
        } else {
            std::ptr::null_mut()
        };
        jni_delete_local_ref(env, local);
        if jni_clear_exception(env) || class.is_null() {
            return;
        }
        if let Err(unused) = launcher.set(Launcher { class, method }) {
            jni_delete_global_ref(env, unused.class);
        }
    }
}

enum Launch {
    Queued,
    Unsupported,
    Failed,
}

fn launch(launcher: &OnceLock<Launcher>, args: &[jvalue]) -> Launch {
    let Some(launcher) = launcher.get() else {
        return Launch::Unsupported;
    };
    with_jni_env(|env| {
        // SAFETY: JNI provides an attached env and the caller supplies the start method's arguments.
        unsafe {
            let Some(call) = (**env).CallStaticBooleanMethodA else {
                return Launch::Failed;
            };
            let started = call(env, launcher.class, launcher.method, args.as_ptr());
            if jni_clear_exception(env) {
                Launch::Failed
            } else if started != JNI_FALSE {
                Launch::Queued
            } else {
                Launch::Unsupported
            }
        }
    })
    .unwrap_or(Launch::Unsupported)
}

pub(crate) fn capture_photo(options: CaptureOptions, reply: impl FnOnce(CaptureResult) + 'static) {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    CAPTURE_REPLIES.with(|replies| replies.borrow_mut().insert(id, Box::new(reply)));
    let front = options.camera_facing() == CameraFacing::Front;
    let result = match launch(
        &CAMERA,
        &[
            jvalue { j: id },
            jvalue {
                z: if front { JNI_TRUE } else { JNI_FALSE },
            },
        ],
    ) {
        Launch::Queued => return,
        Launch::Unsupported => CaptureResult::Unsupported,
        Launch::Failed => CaptureResult::Failed("could not launch Android camera capture".into()),
    };
    if let Some(reply) = CAPTURE_REPLIES.with(|replies| replies.borrow_mut().remove(&id)) {
        reply(result);
    }
}

pub(crate) fn request_location(
    accuracy: LocationAccuracy,
    timeout_ms: u32,
    reply: impl FnOnce(LocationResult) + 'static,
) {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    LOCATION_REPLIES.with(|replies| replies.borrow_mut().insert(id, Box::new(reply)));
    let fine = accuracy == LocationAccuracy::Fine;
    let result = match launch(
        &LOCATION,
        &[
            jvalue { j: id },
            jvalue {
                z: if fine { JNI_TRUE } else { JNI_FALSE },
            },
            jvalue {
                j: jlong::from(timeout_ms),
            },
        ],
    ) {
        Launch::Queued => return,
        Launch::Unsupported => LocationResult::Unsupported,
        Launch::Failed => {
            LocationResult::Failed("could not launch Android location request".into())
        }
    };
    if let Some(reply) = LOCATION_REPLIES.with(|replies| replies.borrow_mut().remove(&id)) {
        reply(result);
    }
}

struct CapturedPhoto(PathBuf);

impl FileHandleProvider for CapturedPhoto {
    fn reader(&self) -> std::io::Result<Box<dyn std::io::Read + Send>> {
        Ok(Box::new(std::fs::File::open(&self.0)?))
    }

    fn size(&self) -> Option<u64> {
        std::fs::metadata(&self.0).ok().map(|m| m.len())
    }
}

impl Drop for CapturedPhoto {
    fn drop(&mut self) {
        let path = std::mem::take(&mut self.0);
        hobel_core::task::spawn("hobel-capture-cleanup", move || {
            std::fs::remove_file(path).ok();
        })
        .ok();
    }
}

unsafe extern "system" fn native_capture_result(
    env: *mut JNIEnv,
    _: jclass,
    id: jlong,
    status: jint,
    value: jstring,
) {
    jni_guard((), || {
        // SAFETY: The callback supplies valid JNI handles or a null value.
        let value = unsafe { from_jstring(env, value) }.filter(|s| !s.is_empty());
        let (photo, message) = if status == 0 {
            let handle = value.map(|path| {
                let path = PathBuf::from(path);
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("photo.jpg")
                    .to_owned();
                FileHandle::from_provider(name, CapturedPhoto(path)).with_mime("image/jpeg")
            });
            (handle, None)
        } else {
            (None, value)
        };
        if let Some(reply) = CAPTURE_REPLIES.with(|replies| replies.borrow_mut().remove(&id)) {
            reply(crate::capture::android_result(status, photo, message));
        }
    });
}

unsafe extern "system" fn native_location_result(
    env: *mut JNIEnv,
    _: jclass,
    id: jlong,
    status: jint,
    latitude: jdouble,
    longitude: jdouble,
    accuracy: jfloat,
    altitude: jdouble,
    timestamp: jlong,
    message: jstring,
) {
    jni_guard((), || {
        if let Some(reply) = LOCATION_REPLIES.with(|replies| replies.borrow_mut().remove(&id)) {
            // SAFETY: The callback supplies valid JNI handles or a null message.
            let message = unsafe { from_jstring(env, message) }.filter(|s| !s.is_empty());
            reply(crate::location::android_result(
                status, latitude, longitude, accuracy, altitude, timestamp, message,
            ));
        }
    });
}
