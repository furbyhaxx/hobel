//! Android sandbox paths and locale preferences from the host view.

#![allow(unsafe_code)]

use std::ptr;

use jni_sys::{JNIEnv, jobject, jstring};

use crate::platform::android::{
    bridge::{from_jstring, jni_guard},
    machine::Event,
};

/// # Safety
/// `env` must be the current thread's JNI environment, and each string a valid local reference
/// or null.
pub(super) unsafe fn register(
    env: *mut JNIEnv,
    files: jstring,
    cache: jstring,
    no_backup_files: jstring,
    downloads: jstring,
    locales: jstring,
) {
    // SAFETY: the caller supplies live JNI arguments.
    unsafe {
        if let Some(tags) = from_jstring(env, locales) {
            hobel_i18n::set_android_languages(&tags);
            super::spell::register(&tags);
        }
        if let (Some(files), Some(cache)) = (from_jstring(env, files), from_jstring(env, cache)) {
            hobel_core::dirs::set_android_paths(
                files.into(),
                cache.into(),
                from_jstring(env, no_backup_files).map(Into::into),
                from_jstring(env, downloads).map(Into::into),
            );
        }
    }
}

pub(super) unsafe extern "system" fn native_locales_changed(
    env: *mut JNIEnv,
    this: jobject,
    locales: jstring,
) {
    jni_guard((), || {
        // SAFETY: ART supplies the current thread's JNI environment and a live string reference.
        if let Some(tags) = unsafe { from_jstring(env, locales) } {
            hobel_i18n::set_android_languages(&tags);
            super::spell::register(&tags);
            crate::platform::languages::notify_setting_change();
            let _ = super::emit::dispatch(env, this, Event::Wake, ptr::null_mut());
        }
    })
}
