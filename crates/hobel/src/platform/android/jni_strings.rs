#![allow(unsafe_code)]

use std::ptr;

use jni_sys::{JNIEnv, jobjectArray, jsize};

use super::bridge::{jni_clear_exception, jni_delete_local_ref, to_jstring};

pub(super) unsafe fn to_jstring_array<'a>(
    env: *mut JNIEnv,
    items: impl ExactSizeIterator<Item = &'a str>,
) -> Option<jobjectArray> {
    let len = jsize::try_from(items.len()).ok()?;
    // SAFETY: `env` is valid; this transfers the array ref and releases its temporary refs.
    unsafe {
        let find_class = (**env).FindClass?;
        let new_array = (**env).NewObjectArray?;
        let set_element = (**env).SetObjectArrayElement?;
        let class = find_class(env, c"java/lang/String".as_ptr());
        if jni_clear_exception(env) || class.is_null() {
            return None;
        }
        let array = new_array(env, len, class, ptr::null_mut());
        jni_delete_local_ref(env, class);
        if jni_clear_exception(env) || array.is_null() {
            return None;
        }
        for (index, item) in (0..len).zip(items) {
            let Some(string) = to_jstring(env, item) else {
                jni_delete_local_ref(env, array);
                return None;
            };
            set_element(env, array, index, string);
            jni_delete_local_ref(env, string);
            if jni_clear_exception(env) {
                jni_delete_local_ref(env, array);
                return None;
            }
        }
        Some(array)
    }
}
