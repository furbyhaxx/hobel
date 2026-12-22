//! Settings and lifecycle notifications from the Android UI thread.

#![allow(unsafe_code)]

use std::{ffi::c_void, ptr};

use jni_sys::{JNI_FALSE, JNIEnv, JNINativeMethod, jboolean, jfloat, jint, jlong, jobject};

use crate::platform::android::bridge::{jni_guard, jni_method};
use crate::platform::android::machine::Event;
use crate::platform::android::preferences::{self, Preferences, accent_from_argb, sanitize_font_scale};

use super::emit::dispatch;

pub(super) fn native_methods() -> [JNINativeMethod; 7] {
    [
        jni_method(c"nativeTouchSettings", c"(IFI)V", native_touch_settings as *const () as *mut c_void),
        jni_method(c"nativeDisplayFeatures", c"([IF)V", native_display_features as *const () as *mut c_void),
        jni_method(c"nativeHardwareKeyboardPresent", c"(Z)V", native_hardware_keyboard as *const () as *mut c_void),
        jni_method(c"nativeSystemPreferences", c"(ZFZZJJ[IZZ)V", native_preferences as *const () as *mut c_void),
        jni_method(c"nativeVisibilityChanged", c"(Z)V", native_visibility as *const () as *mut c_void),
        jni_method(c"nativeFocusChanged", c"(Z)V", native_focus as *const () as *mut c_void),
        jni_method(c"nativeMemoryWarning", c"(I)V", native_memory_warning as *const () as *mut c_void),
    ]
}

unsafe extern "system" fn native_touch_settings(
    _env: *mut JNIEnv, _this: jobject, pixels: jint, density: jfloat, double_tap_ms: jint,
) {
    jni_guard((), || {
        super::with_host_mut(|host| host.stack.set_touch_settings(pixels, density, double_tap_ms));
    });
}

unsafe extern "system" fn native_hardware_keyboard(env: *mut JNIEnv, this: jobject, present: jboolean) {
    jni_guard((), || {
        let present = present != JNI_FALSE;
        let (dark, mut prefs) = preferences::current();
        prefs.hardware_keyboard = present;
        preferences::store(dark, prefs);
        dispatch(env, this, Event::HardwareKeyboardChanged(present), ptr::null_mut());
    });
}

unsafe extern "system" fn native_display_features(
    env: *mut JNIEnv, this: jobject, packed: jni_sys::jintArray, density: jfloat,
) {
    jni_guard((), || {
        if packed.is_null() || !density.is_finite() || density <= 0.0 { return; }
        // SAFETY: ART provides a live integer array; read exactly its length on this thread.
        let values = unsafe {
            let Some(length) = (**env).GetArrayLength else { return };
            let Some(read) = (**env).GetIntArrayRegion else { return };
            let len = length(env, packed);
            let mut values = vec![0; len as usize];
            if len > 0 {
                read(env, packed, 0, len, values.as_mut_ptr());
                if super::super::bridge::jni_clear_exception(env) { return; }
            }
            values
        };
        let features = preferences::display_features(&values, density);
        if super::with_host_mut(|host| host.stack.set_display_features(features)) == Some(true) {
            dispatch(env, this, Event::Wake, ptr::null_mut());
        }
    });
}

unsafe fn read_palette(env: *mut JNIEnv, palette: jni_sys::jintArray) -> Option<[i32; 12]> {
    if palette.is_null() { return None; }
    let mut values = [0; 12];
    // SAFETY: the callback owns this thread's JNI environment and checks the array size first.
    unsafe {
        let len = (**env).GetArrayLength?(env, palette);
        if len != values.len() as jint { return None; }
        (**env).GetIntArrayRegion?(env, palette, 0, len, values.as_mut_ptr());
        if super::super::bridge::jni_clear_exception(env) { return None; }
    }
    Some(values)
}

#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn native_preferences(
    env: *mut JNIEnv,
    this: jobject,
    dark: jboolean,
    font_scale: jfloat,
    reduced_motion: jboolean,
    increased_contrast: jboolean,
    light_argb: jlong,
    dark_argb: jlong,
    palette: jni_sys::jintArray,
    round_screen: jboolean,
    initial: jboolean,
) {
    jni_guard((), || {
        let dark = dark != JNI_FALSE;
        let prefs = Preferences {
            text_scale: sanitize_font_scale(font_scale),
            reduced_motion: reduced_motion != JNI_FALSE,
            increased_contrast: increased_contrast != JNI_FALSE,
            accent: accent_from_argb(light_argb, dark_argb),
            // SAFETY: ART passes a nullable IntArray valid for this callback.
            dynamic_palette: unsafe { read_palette(env, palette) },
            round_screen: round_screen != JNI_FALSE,
            hardware_keyboard: initial == JNI_FALSE && preferences::current().1.hardware_keyboard,
        };
        preferences::store(dark, prefs);
        if initial == JNI_FALSE {
            for event in [
                Event::DarkModeChanged(dark),
                Event::TextScaleChanged(prefs.text_scale),
                Event::ReduceMotionChanged(prefs.reduced_motion),
                Event::IncreasedContrastChanged(prefs.increased_contrast),
                Event::AccentChanged(prefs.accent, prefs.dynamic_palette),
                Event::RoundScreenChanged(prefs.round_screen),
            ] {
                dispatch(env, this, event, ptr::null_mut());
            }
        }
    });
}

unsafe extern "system" fn native_visibility(env: *mut JNIEnv, this: jobject, visible: jboolean) {
    event(env, this, Event::VisibilityChanged(visible != JNI_FALSE));
}

unsafe extern "system" fn native_focus(env: *mut JNIEnv, this: jobject, focused: jboolean) {
    event(env, this, Event::FocusChanged(focused != JNI_FALSE));
}

unsafe extern "system" fn native_memory_warning(env: *mut JNIEnv, this: jobject, level: jint) {
    if let Ok(level) = u32::try_from(level) {
        event(env, this, Event::MemoryWarning { level });
    }
}

fn event(env: *mut JNIEnv, this: jobject, event: Event) {
    jni_guard((), || { dispatch(env, this, event, ptr::null_mut()); });
}
