//! Android settings, presentation and authentication callbacks on the UI thread.

#![allow(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{CStr, c_void};
use std::ptr;
use std::sync::{Mutex, Weak};

use jni_sys::{JNI_FALSE, JNI_OK, JNIEnv, JNINativeMethod, jboolean, jclass, jint, jlong, jmethodID, jobject, jstring, jvalue};

use crate::biometrics::{BiometricAvailability, BiometricPromptSpec, BiometricResult, android_availability, android_result};
use crate::system_ui::{ScreenOrientation, SystemBarsAppearance, SystemBarsMode};

use super::bridge::{self, LocalRef, jni_clear_exception, jni_guard, jni_method};
use super::host::ViewBridge;

type Reply = Box<dyn FnOnce(BiometricResult)>;

thread_local! {
    static VIEW: RefCell<Weak<Mutex<Option<ViewBridge>>>> = const { RefCell::new(Weak::new()) };
    static NEXT_ID: Cell<jlong> = const { Cell::new(0) };
    static PENDING: RefCell<HashMap<jlong, Reply>> = RefCell::new(HashMap::new());
}

pub(in crate::platform::android) struct Methods {
    open_settings: jmethodID,
    availability: jmethodID,
    authenticate: jmethodID,
    keep_awake: jmethodID,
    orientation: jmethodID,
    bars: jmethodID,
    bar_appearance: jmethodID,
    pub(super) auth: jmethodID,
    pub(super) share_files: jmethodID,
}

impl Methods {
    pub(in crate::platform::android) fn new(get: impl Fn(&CStr, &CStr) -> jmethodID) -> Self {
        Self {
            open_settings: get(c"openAppSettings", c"()Z"),
            availability: get(c"biometricAvailability", c"(Z)I"),
            authenticate: get(c"postBiometricPrompt", c"(JLjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)Z"),
            keep_awake: get(c"applyKeepAwake", c"(Z)V"),
            orientation: get(c"postScreenOrientation", c"(I)V"),
            bars: get(c"postSystemBars", c"(I)V"),
            bar_appearance: get(c"postSystemBarsAppearance", c"(II)V"),
            auth: get(c"postAuthSession", c"(JLjava/lang/String;)Z"),
            share_files: get(c"postShareFiles", c"(JLjava/lang/String;Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;[Ljava/lang/String;[[B)Z"),
        }
    }
}

pub(in crate::platform::android) fn register_connectivity(env: *mut JNIEnv) {
    let method = jni_method(c"nativeStatus", c"(ZIZ)V", native_network_status as *const () as *mut c_void);
    // SAFETY: JNI_OnLoad supplied a valid environment and descriptor.
    unsafe { bridge::register_natives(env, c"dev/hobel/HobelConnectivity", &[method]) };
}

pub(in crate::platform::android) fn native_methods() -> [JNINativeMethod; 2] {
    [
        jni_method(c"nativeBiometricResult", c"(JILjava/lang/String;)V", native_biometric_result as *const () as *mut c_void),
        jni_method(c"nativeRestoreSystemBarsAppearance", c"(II)V", native_restore_system_bars_appearance as *const () as *mut c_void),
    ]
}

pub(in crate::platform::android) fn register_view(view: Weak<Mutex<Option<ViewBridge>>>) {
    VIEW.with(|slot| slot.replace(view));
}

unsafe extern "system" fn native_network_status(_: *mut JNIEnv, _: jclass, online: jboolean, kind: jint, metered: jboolean) {
    jni_guard((), || crate::connectivity::publish_android(online != JNI_FALSE, kind, metered != JNI_FALSE));
}

unsafe extern "system" fn native_biometric_result(env: *mut JNIEnv, _: jobject, id: jlong, code: jint, message: jstring) {
    jni_guard((), || {
        // SAFETY: `message` is null or a live local reference supplied by ART.
        let message = unsafe { bridge::from_jstring(env, message) };
        finish(id, android_result(code, message));
    });
}

unsafe extern "system" fn native_restore_system_bars_appearance(_: *mut JNIEnv, _: jobject, status_bar: jint, navigation_bar: jint) {
    jni_guard((), || crate::system_ui::restore_bars_appearance(status_bar, navigation_bar));
}

fn finish(id: jlong, answer: BiometricResult) {
    if let Some(reply) = PENDING.with(|pending| pending.borrow_mut().remove(&id)) {
        reply(answer);
    }
}

pub(super) fn with_view<R>(select: impl FnOnce(&Methods) -> jmethodID, f: impl FnOnce(*mut JNIEnv, jobject, jmethodID) -> Option<R>) -> Option<R> {
    let view = VIEW.with(|slot| slot.borrow().upgrade())?;
    bridge::with_jni_env(|env| {
        let (obj, method) = {
            let guard = view.lock().unwrap_or_else(|e| e.into_inner());
            let target = guard.as_ref()?;
            let method = select(&target.system_api);
            if method.is_null() { return None; }
            // SAFETY: The live global reference is held under the lock, on an attached thread.
            let obj = unsafe { LocalRef::promote(env, target.obj) }?;
            (obj, method)
        };
        f(env, obj.obj(), method)
    }).flatten()
}

pub(crate) fn biometric_availability(allow_credential: bool) -> BiometricAvailability {
    with_view(|m| m.availability, |env, obj, method| {
        // SAFETY: The view is retained and the JNI descriptor is `(Z)I`.
        unsafe {
            let args = [jvalue { z: allow_credential.into() }];
            let result = ((**env).CallIntMethodA?)(env, obj, method, args.as_ptr());
            (!jni_clear_exception(env)).then(|| android_availability(result))
        }
    }).unwrap_or(BiometricAvailability::Unsupported)
}

pub(crate) fn authenticate(spec: BiometricPromptSpec, reply: impl FnOnce(BiometricResult) + 'static) {
    let id = NEXT_ID.with(|next| {
        let id = next.get().wrapping_add(1);
        next.set(id);
        id
    });
    PENDING.with(|pending| pending.borrow_mut().insert(id, Box::new(reply)));
    let posted = with_view(|m| m.authenticate, |env, obj, method| {
        // SAFETY: `env` and the view/method pair are live with the declared prompt descriptor.
        unsafe { post_prompt(env, obj, method, id, &spec) }
    });
    match posted {
        Some(true) => {}
        Some(false) => finish(id, BiometricResult::Failed("could not post Android authentication prompt".into())),
        None => finish(id, BiometricResult::Unsupported),
    }
}

unsafe fn post_prompt(env: *mut JNIEnv, obj: jobject, method: jmethodID, id: jlong, spec: &BiometricPromptSpec) -> Option<bool> {
    // SAFETY: The JNI handles and descriptor are valid by contract. The local frame owns the strings.
    unsafe {
        let (push, pop, call) = ((**env).PushLocalFrame?, (**env).PopLocalFrame?, (**env).CallBooleanMethodA?);
        if push(env, 4) != JNI_OK {
            jni_clear_exception(env);
            return Some(false);
        }
        let result = (|| {
            let args = [
                jvalue { j: id },
                jvalue { l: bridge::to_jstring(env, &spec.title)? },
                jvalue { l: bridge::to_jstring(env, &spec.subtitle)? },
                jvalue { l: bridge::to_jstring(env, &spec.description)? },
                jvalue { l: bridge::to_jstring(env, &spec.cancel_label)? },
                jvalue { z: spec.allow_device_credential.into() },
            ];
            let result = call(env, obj, method, args.as_ptr());
            Some(!jni_clear_exception(env) && result != JNI_FALSE)
        })();
        pop(env, ptr::null_mut());
        Some(result.unwrap_or(false))
    }
}

pub(crate) fn open_app_settings() -> bool {
    with_view(|m| m.open_settings, |env, obj, method| {
        // SAFETY: The view is retained and the JNI descriptor is `()Z`.
        unsafe {
            let result = ((**env).CallBooleanMethodA?)(env, obj, method, ptr::null());
            Some(!jni_clear_exception(env) && result != JNI_FALSE)
        }
    }).unwrap_or(false)
}

pub(crate) fn set_screen_orientation(orientation: ScreenOrientation) {
    let code = match orientation {
        ScreenOrientation::Auto => 0,
        ScreenOrientation::Portrait => 1,
        ScreenOrientation::Landscape => 2,
    };
    post_int(|m| m.orientation, code);
}

pub(crate) fn set_system_bars(mode: SystemBarsMode) {
    let code = match mode {
        SystemBarsMode::Normal => 0,
        SystemBarsMode::Hidden => 1,
        SystemBarsMode::Immersive => 2,
    };
    post_int(|m| m.bars, code);
}

pub(crate) fn set_system_bars_appearance(appearance: SystemBarsAppearance) {
    let status = crate::system_ui::encode_bar_icons(appearance.status_bar);
    let navigation = crate::system_ui::encode_bar_icons(appearance.navigation_bar);
    post_two_ints(|m| m.bar_appearance, status, navigation);
}

pub(in crate::platform::android) fn sync_bars_appearance() {
    let appearance = crate::system_ui::system_bars_appearance();
    if appearance != SystemBarsAppearance::AUTO {
        set_system_bars_appearance(appearance);
    }
}

fn post_int(select: impl FnOnce(&Methods) -> jmethodID, code: jint) {
    with_view(select, |env, obj, method| {
        // SAFETY: The view is retained and the JNI descriptor is `(I)V`.
        unsafe {
            ((**env).CallVoidMethodA?)(env, obj, method, [jvalue { i: code }].as_ptr());
            jni_clear_exception(env);
        }
        Some(())
    });
}

fn post_two_ints(select: impl FnOnce(&Methods) -> jmethodID, first: jint, second: jint) {
    with_view(select, |env, obj, method| {
        // SAFETY: The view is retained and the JNI descriptor is `(II)V`.
        unsafe {
            ((**env).CallVoidMethodA?)(env, obj, method, [jvalue { i: first }, jvalue { i: second }].as_ptr());
            jni_clear_exception(env);
        }
        Some(())
    });
}

pub(in crate::platform::android) fn apply_keep_awake(keep_awake: bool) {
    with_view(|m| m.keep_awake, |env, obj, method| {
        // SAFETY: The view is retained and the JNI descriptor is `(Z)V`.
        unsafe { bridge::call_void_bool(env, obj, method, keep_awake) };
        Some(())
    });
}

pub(in crate::platform::android) fn apply_keep_awake_to(env: *mut JNIEnv, view: &ViewBridge, keep_awake: bool) {
    if view.system_api.keep_awake.is_null() { return; }
    // SAFETY: The shutdown guard owns the live view and `env` belongs to the UI thread.
    unsafe { bridge::call_void_bool(env, view.obj, view.system_api.keep_awake, keep_awake) };
}
