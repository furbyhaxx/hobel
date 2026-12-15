//! Android spell sessions run outside the UI thread and the host bridge lock.
#![allow(unsafe_code)]

use std::ptr;

use jni_sys::{JNIEnv, JNI_OK, jmethodID, jobject, jvalue};

use super::{ViewBridge, view_bridge_global};
use crate::platform::android::bridge::{
    from_jstring, jni_clear_exception, to_jstring, with_jni_env,
};

pub(super) fn register(tags: &str) {
    hobel_spell::android::set_system_backend(tags, check, learn);
}

fn with_view<T>(
    method: fn(&ViewBridge) -> jmethodID,
    call: impl FnOnce(*mut JNIEnv, jobject, jmethodID) -> Option<T>,
) -> Option<T> {
    let bridge = view_bridge_global()?;
    with_jni_env(|env| {
        // SAFETY: a local frame owns the view and strings for this attached thread only.
        unsafe {
            let new_ref = (**env).NewLocalRef?;
            let pop = (**env).PopLocalFrame?;
            if (**env).PushLocalFrame?(env, 4) != JNI_OK {
                jni_clear_exception(env);
                return None;
            }
            let target = bridge.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|view| {
                let id = method(view);
                if id.is_null() { return None; }
                let obj = new_ref(env, view.obj);
                (!jni_clear_exception(env) && !obj.is_null()).then_some((obj, id))
            });
            let result = target.and_then(|(obj, id)| call(env, obj, id));
            pop(env, ptr::null_mut());
            result
        }
    })?
}

fn check(language: &str, text: &str) -> Option<String> {
    with_view(|view| view.check_spelling, |env, obj, method| {
        // SAFETY: checkSpelling(String, String) returns a nullable String in this frame.
        unsafe {
            let args = [jvalue { l: to_jstring(env, language)? }, jvalue { l: to_jstring(env, text)? }];
            let reply = (**env).CallObjectMethodA?(env, obj, method, args.as_ptr());
            if jni_clear_exception(env) { return None; }
            from_jstring(env, reply)
        }
    })
}

fn learn(word: &str) {
    with_view(|view| view.add_to_dictionary, |env, obj, method| {
        // SAFETY: addToDictionary(String) posts the write and returns void.
        unsafe {
            let arg = jvalue { l: to_jstring(env, word)? };
            (**env).CallVoidMethodA?(env, obj, method, &arg);
            jni_clear_exception(env);
            Some(())
        }
    });
}
