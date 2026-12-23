//! Android JNI bridge to `dev.hobel.HobelMediaService` (`MediaSession`, `Notification.MediaStyle`
//! foreground service, `AudioManager` audio focus, and `ACTION_AUDIO_BECOMING_NOISY`).

#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_void};
use std::ptr;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use jni_sys::{
    JNI_EDETACHED, JNI_OK, JNI_VERSION_1_6, JNIEnv, JNINativeMethod, JavaVM, jbyte, jbyteArray,
    jclass, jdouble, jint, jmethodID, jobject, jsize, jstring, jvalue,
};

use crate::lock::lock;

use super::{AudioFocusEvent, Inner, MediaAction, MediaMetadata, MediaPlaybackStatus};

const CLASS_NAME: &CStr = c"dev/hobel/HobelMediaService";

const ACTION_PLAY: jint = 0;
const ACTION_PAUSE: jint = 1;
const ACTION_TOGGLE_PLAY_PAUSE: jint = 2;
const ACTION_STOP: jint = 3;
const ACTION_NEXT: jint = 4;
const ACTION_PREVIOUS: jint = 5;
const ACTION_SEEK_TO: jint = 6;
const ACTION_SEEK_BY: jint = 7;
const ACTION_FOCUS_LOST: jint = 8;
const ACTION_FOCUS_LOST_TRANSIENT: jint = 9;
const ACTION_FOCUS_DUCK_ON: jint = 10;
const ACTION_FOCUS_DUCK_OFF: jint = 11;
const ACTION_FOCUS_GAINED: jint = 12;
const ACTION_BECOMING_NOISY: jint = 13;
const ACTION_GRANTED: jint = 14;
const ACTION_DENIED: jint = 15;

struct Bridge {
    vm: *mut JavaVM,
    class: jclass,
    set_metadata: jmethodID,
    set_playback: jmethodID,
    set_skip_intervals: jmethodID,
    request_focus: jmethodID,
    abandon_focus: jmethodID,
    stop_session: jmethodID,
}

// SAFETY: `JavaVM*`, global `jclass`, and static `jmethodID`s are process-wide for ART's lifetime
// and accessed through thread-attached `JNIEnv*`.
unsafe impl Send for Bridge {}
// SAFETY: `Bridge` is immutable after `OnceLock` initialization.
unsafe impl Sync for Bridge {}

static BRIDGE: OnceLock<Bridge> = OnceLock::new();
static ACTIVE: Mutex<Option<Weak<Inner>>> = Mutex::new(None);

struct DetachGuard(*mut JavaVM);

impl Drop for DetachGuard {
    fn drop(&mut self) {
        // SAFETY: `self.0` is the live process `JavaVM*` that attached this thread.
        unsafe {
            if let Some(detach) = (**self.0).DetachCurrentThread {
                let _ = detach(self.0);
            }
        }
    }
}

/// Registers `dev.hobel.HobelMediaService.nativeMediaAction` and caches static method IDs.
///
/// Called from `crates/hobel/src/platform/android/host/jni.rs` inside `JNI_OnLoad`.
///
/// # Safety
/// `env` must be a valid `JNIEnv*` for the thread running `JNI_OnLoad`.
#[doc(hidden)]
pub unsafe fn register_jni(env: *mut c_void) -> bool {
    if env.is_null() {
        return false;
    }
    if BRIDGE.get().is_some() {
        return true;
    }
    let env = env.cast::<JNIEnv>();
    // SAFETY: Caller guarantees `env` is a valid JNIEnv* on the calling thread.
    unsafe {
        let mut vm: *mut JavaVM = ptr::null_mut();
        let Some(get_vm) = (**env).GetJavaVM else {
            return false;
        };
        if get_vm(env, &mut vm) != JNI_OK || vm.is_null() {
            return false;
        }
        let (
            Some(find_class),
            Some(get_static_method),
            Some(new_global_ref),
            Some(register_natives),
        ) = (
            (**env).FindClass,
            (**env).GetStaticMethodID,
            (**env).NewGlobalRef,
            (**env).RegisterNatives,
        )
        else {
            return false;
        };

        let cls = find_class(env, CLASS_NAME.as_ptr());
        if cls.is_null() {
            clear_exception(env);
            return false;
        }

        let native_methods = [JNINativeMethod {
            name: c"nativeMediaAction".as_ptr().cast_mut(),
            signature: c"(ID)V".as_ptr().cast_mut(),
            fnPtr: native_media_action as *const () as *mut c_void,
        }];
        if register_natives(
            env,
            cls,
            native_methods.as_ptr(),
            native_methods.len() as jint,
        ) != JNI_OK
        {
            clear_exception(env);
            delete_local_ref(env, cls);
            return false;
        }

        let lookup = |name: &CStr, sig: &CStr| -> jmethodID {
            let id = get_static_method(env, cls, name.as_ptr(), sig.as_ptr());
            clear_exception(env);
            id
        };

        let set_metadata = lookup(
            c"setMetadata",
            c"(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;J[B)V",
        );
        let set_playback = lookup(c"setPlayback", c"(IJF)V");
        let set_skip_intervals = lookup(c"setSkipIntervals", c"(DD)V");
        let request_focus = lookup(c"requestAudioFocus", c"(J)Z");
        let abandon_focus = lookup(c"abandonAudioFocus", c"(J)V");
        let stop_session = lookup(c"stopSession", c"()V");

        let ok = !set_metadata.is_null()
            && !set_playback.is_null()
            && !set_skip_intervals.is_null()
            && !request_focus.is_null()
            && !abandon_focus.is_null()
            && !stop_session.is_null();

        let global = if ok {
            new_global_ref(env, cls)
        } else {
            ptr::null_mut()
        };
        clear_exception(env);
        delete_local_ref(env, cls);

        if global.is_null() {
            return false;
        }

        BRIDGE.set(Bridge {
            vm,
            class: global,
            set_metadata,
            set_playback,
            set_skip_intervals,
            request_focus,
            abandon_focus,
            stop_session,
        })
        .ok();
        true
    }
}

unsafe extern "system" fn native_media_action(
    _env: *mut JNIEnv,
    _class: jclass,
    kind: jint,
    value: jdouble,
) {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some(inner) = lock(&ACTIVE).as_ref().and_then(Weak::upgrade) else {
            return;
        };
        match kind {
            ACTION_PLAY => inner.push_os_action(MediaAction::Play),
            ACTION_PAUSE => inner.push_os_action(MediaAction::Pause),
            ACTION_TOGGLE_PLAY_PAUSE => inner.push_os_action(MediaAction::TogglePlayPause),
            ACTION_STOP => inner.push_os_action(MediaAction::Stop),
            ACTION_NEXT => inner.push_os_action(MediaAction::Next),
            ACTION_PREVIOUS => inner.push_os_action(MediaAction::Previous),
            ACTION_SEEK_TO => inner.push_os_action(MediaAction::SeekTo(value)),
            ACTION_SEEK_BY => inner.push_os_action(MediaAction::SeekBy(value)),
            ACTION_GRANTED | ACTION_DENIED => {
                inner.focus_result(value as u32, kind == ACTION_GRANTED)
            }
            ACTION_FOCUS_LOST => inner.push_os_focus(AudioFocusEvent::Lost),
            ACTION_FOCUS_LOST_TRANSIENT => inner.push_os_focus(AudioFocusEvent::LostTransient),
            ACTION_FOCUS_DUCK_ON => inner.push_os_focus(AudioFocusEvent::Duck),
            ACTION_FOCUS_DUCK_OFF | ACTION_FOCUS_GAINED => {
                inner.push_os_focus(AudioFocusEvent::Gained);
            }
            ACTION_BECOMING_NOISY => inner.push_os_focus(AudioFocusEvent::BecomingNoisy),
            _ => {}
        }
    }))
    .ok();
}

fn with_bridge(f: impl FnOnce(*mut JNIEnv, &Bridge)) {
    let Some(bridge) = BRIDGE.get() else { return };
    let mut env_ptr: *mut c_void = ptr::null_mut();
    // SAFETY: `bridge.vm` is the process JavaVM* captured during `JNI_OnLoad`.
    let rc = unsafe {
        let Some(get_env) = (**bridge.vm).GetEnv else {
            return;
        };
        get_env(bridge.vm, &mut env_ptr, JNI_VERSION_1_6)
    };
    let _detach = if rc == JNI_EDETACHED {
        // SAFETY: Attaching this Rust thread to `bridge.vm` populates `env_ptr`.
        let attach_rc = unsafe {
            let Some(attach) = (**bridge.vm).AttachCurrentThread else {
                return;
            };
            attach(bridge.vm, &mut env_ptr, ptr::null_mut())
        };
        if attach_rc != JNI_OK || env_ptr.is_null() {
            return;
        }
        Some(DetachGuard(bridge.vm))
    } else if rc == JNI_OK && !env_ptr.is_null() {
        None
    } else {
        return;
    };
    f(env_ptr.cast::<JNIEnv>(), bridge);
}

unsafe fn clear_exception(env: *mut JNIEnv) {
    // SAFETY: `env` is attached on the calling thread.
    unsafe {
        if let Some(check) = (**env).ExceptionCheck
            && check(env) != 0
            && let Some(clear) = (**env).ExceptionClear
        {
            clear(env);
        }
    }
}

unsafe fn delete_local_ref(env: *mut JNIEnv, obj: jobject) {
    if obj.is_null() {
        return;
    }
    // SAFETY: `env` is attached on the calling thread and `obj` is a local ref.
    unsafe {
        if let Some(del) = (**env).DeleteLocalRef {
            del(env, obj);
        }
    }
}

unsafe fn to_jstring(env: *mut JNIEnv, text: &str) -> jstring {
    let clean = text.replace('\0', "");
    let Ok(cstr) = CString::new(clean) else {
        return ptr::null_mut();
    };
    // SAFETY: `env` is attached and `cstr` is NUL-terminated UTF-8.
    unsafe {
        let Some(new_str) = (**env).NewStringUTF else {
            return ptr::null_mut();
        };
        let jstr = new_str(env, cstr.as_ptr());
        clear_exception(env);
        jstr
    }
}

unsafe fn to_jbyte_array(env: *mut JNIEnv, bytes: &[u8]) -> jbyteArray {
    let Ok(len) = jsize::try_from(bytes.len()) else {
        return ptr::null_mut();
    };
    // SAFETY: `env` is attached and `bytes` is valid for `len` bytes.
    unsafe {
        let (Some(new_arr), Some(set_region)) = ((**env).NewByteArray, (**env).SetByteArrayRegion)
        else {
            return ptr::null_mut();
        };
        let arr = new_arr(env, len);
        if arr.is_null() {
            clear_exception(env);
            return ptr::null_mut();
        }
        set_region(env, arr, 0, len, bytes.as_ptr().cast::<jbyte>());
        clear_exception(env);
        arr
    }
}

pub(super) struct Native {
    owner: Weak<Inner>,
    attempt: Option<u32>,
}

impl Native {
    pub(super) fn new(inner: &Arc<Inner>) -> Option<Self> {
        let weak = Arc::downgrade(inner);
        let previous = lock(&ACTIVE)
            .replace(weak.clone())
            .and_then(|w| w.upgrade());
        if let Some(previous) = previous {
            super::MediaControls(previous).abandon_focus();
        }
        Some(Self {
            owner: weak,
            attempt: None,
        })
    }

    /// Only the newest session drives the process-wide service; a replaced one stays silent.
    fn is_active(&self) -> bool {
        lock(&ACTIVE)
            .as_ref()
            .is_some_and(|owner| Weak::ptr_eq(owner, &self.owner))
    }

    pub(super) fn set_metadata(&mut self, meta: &MediaMetadata) {
        if !self.is_active() {
            return;
        }
        // SAFETY: `env` is attached on this thread and `b` holds process-wide JNI handles.
        with_bridge(|env, b| unsafe {
            let Some(call) = (**env).CallStaticVoidMethodA else {
                return;
            };
            let title = to_jstring(env, meta.title_str());
            let artist = meta
                .artist_str()
                .map_or(ptr::null_mut(), |s| to_jstring(env, s));
            let album = meta
                .album_str()
                .map_or(ptr::null_mut(), |s| to_jstring(env, s));
            let duration_ms = meta
                .duration_secs()
                .map_or(-1i64, |s| (s * 1000.0).round().max(0.0) as i64);
            let art = meta
                .artwork_png_bytes()
                .map_or(ptr::null_mut(), |bytes| to_jbyte_array(env, bytes));
            let args = [
                jvalue { l: title },
                jvalue { l: artist },
                jvalue { l: album },
                jvalue { j: duration_ms },
                jvalue { l: art },
            ];
            call(env, b.class, b.set_metadata, args.as_ptr());
            clear_exception(env);
            delete_local_ref(env, title);
            delete_local_ref(env, artist);
            delete_local_ref(env, album);
            delete_local_ref(env, art);
        });
    }

    pub(super) fn set_playback(
        &mut self,
        status: MediaPlaybackStatus,
        position_secs: f64,
        rate: f64,
    ) {
        let code: jint = match status {
            MediaPlaybackStatus::Stopped => 0,
            MediaPlaybackStatus::Paused => 1,
            MediaPlaybackStatus::Playing => 2,
        };
        if !self.is_active() {
            return;
        }
        let pos_ms = (position_secs.max(0.0) * 1000.0).round() as i64;
        let speed = rate as f32;
        // SAFETY: `env` is attached on this thread and `b` holds process-wide JNI handles.
        with_bridge(|env, b| unsafe {
            let Some(call) = (**env).CallStaticVoidMethodA else {
                return;
            };
            let args = [
                jvalue { i: code },
                jvalue { j: pos_ms },
                jvalue { f: speed },
            ];
            call(env, b.class, b.set_playback, args.as_ptr());
            clear_exception(env);
        });
    }

    pub(super) fn set_skip_intervals(&mut self, backward_secs: f64, forward_secs: f64) {
        if !self.is_active() {
            return;
        }
        // SAFETY: `env` is attached on this thread and `b` holds process-wide JNI handles.
        with_bridge(|env, b| unsafe {
            let Some(call) = (**env).CallStaticVoidMethodA else {
                return;
            };
            let args = [jvalue { d: backward_secs }, jvalue { d: forward_secs }];
            call(env, b.class, b.set_skip_intervals, args.as_ptr());
            clear_exception(env);
        });
    }

    pub(super) fn request_deferred(&mut self, attempt: u32) -> bool {
        if !self.is_active() {
            return false;
        }
        let mut submitted = false;
        // SAFETY: `env` is attached on this thread and `b` holds process-wide JNI handles.
        with_bridge(|env, b| unsafe {
            let Some(call) = (**env).CallStaticBooleanMethodA else {
                return;
            };
            let arg = jvalue {
                j: i64::from(attempt),
            };
            submitted = call(env, b.class, b.request_focus, &arg) != 0;
            clear_exception(env);
        });
        if submitted {
            self.attempt = Some(attempt);
        }
        submitted
    }

    pub(super) fn abandon_focus(&mut self) {
        let Some(attempt) = self.attempt.take() else {
            return;
        };
        // SAFETY: `env` is attached on this thread and `b` holds process-wide JNI handles.
        with_bridge(|env, b| unsafe {
            let Some(call) = (**env).CallStaticVoidMethodA else {
                return;
            };
            let arg = jvalue {
                j: i64::from(attempt),
            };
            call(env, b.class, b.abandon_focus, &arg);
            clear_exception(env);
        });
    }

    pub(super) fn stop(&mut self) {
        if !self.is_active() {
            return;
        }
        // SAFETY: `env` is attached on this thread and `b` holds process-wide JNI handles.
        with_bridge(|env, b| unsafe {
            let Some(call) = (**env).CallStaticVoidMethodA else {
                return;
            };
            call(env, b.class, b.stop_session, ptr::null());
            clear_exception(env);
        });
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        self.abandon_focus();
        let mut active = lock(&ACTIVE);
        if active
            .as_ref()
            .is_some_and(|w| Weak::ptr_eq(w, &self.owner))
        {
            *active = None;
        }
    }
}
