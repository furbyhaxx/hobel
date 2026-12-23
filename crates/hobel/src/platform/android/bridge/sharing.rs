use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr;
use std::sync::Arc;

use jni_sys::{JNIEnv, JNINativeMethod, jlong, jobject, jobjectArray, jsize, jstring, jvalue};

use crate::share::{ShareRequest, ShareResult, SharedContent, incoming::INBOX};
use crate::platform::android::{document::{Document, read_jstring_array}, host, jni_strings::to_jstring_array, picker::document_name, system_api::with_view};

use super::{LocalFrame, from_jstring, jni_clear_exception, jni_delete_local_ref, jni_guard, jni_method, to_jstring};

type Reply = Box<dyn FnOnce(ShareResult)>;

thread_local! {
    static NEXT_ID: Cell<jlong> = const { Cell::new(0) };
    static REPLIES: RefCell<HashMap<jlong, Reply>> = RefCell::default();
}

pub(crate) fn share_files(request: ShareRequest, reply: impl FnOnce(ShareResult) + 'static) {
    let id = NEXT_ID.with(|next| { next.set(next.get().wrapping_add(1)); next.get() });
    let posted = with_view(|m| m.share_files, |env, obj, method| {
        // SAFETY: The descriptor matches the prepared arguments and the frame owns local refs.
        unsafe {
            let Some(_frame) = LocalFrame::new(env, 12) else { return Some(false) };
            let Some(result) = (|| {
                let call = (**env).CallBooleanMethodA?;
                let args = [
                    jvalue { j: id },
                    jvalue { l: to_jstring(env, request.text_content())? },
                    jvalue { l: optional_string(env, request.title_text())? },
                    jvalue { l: optional_string(env, request.subject_text())? },
                    jvalue { l: to_jstring_array(env, request.attachments().iter().map(|file| file.name()))? },
                    jvalue { l: to_jstring_array(env, request.attachments().iter().map(|file| file.mime()))? },
                    jvalue { l: byte_arrays(env, &request)? },
                ];
                let posted = call(env, obj, method, args.as_ptr());
                Some(!jni_clear_exception(env) && posted != 0)
            })() else { return Some(false) };
            Some(result)
        }
    });
    match posted {
        Some(true) => { REPLIES.with(|replies| replies.borrow_mut().insert(id, Box::new(reply))); }
        Some(false) => reply(ShareResult::Failed("could not prepare Android share attachments".into())),
        None => reply(ShareResult::Unsupported),
    }
}

unsafe fn optional_string(env: *mut JNIEnv, s: Option<&str>) -> Option<jstring> {
    // SAFETY: Callers provide an attached environment and local frame.
    unsafe { s.map_or(Some(ptr::null_mut()), |value| to_jstring(env, value)) }
}

unsafe fn byte_arrays(env: *mut JNIEnv, request: &ShareRequest) -> Option<jobjectArray> {
    // SAFETY: Callers provide an attached environment and local frame.
    unsafe {
        let jni = &**env;
        let (find, array, bytes, set_bytes, set_item) = (jni.FindClass?, jni.NewObjectArray?, jni.NewByteArray?, jni.SetByteArrayRegion?, jni.SetObjectArrayElement?);
        let count = jsize::try_from(request.attachments().len()).ok()?;
        let class = find(env, c"[B".as_ptr());
        if jni_clear_exception(env) || class.is_null() { return None; }
        let list = array(env, count, class, ptr::null_mut());
        if jni_clear_exception(env) || list.is_null() { return None; }
        for (i, file) in (0..count).zip(request.attachments()) {
            let len = jsize::try_from(file.bytes().len()).ok()?;
            let byte_array = bytes(env, len);
            if jni_clear_exception(env) || byte_array.is_null() { return None; }
            set_bytes(env, byte_array, 0, len, file.bytes().as_ptr().cast());
            if jni_clear_exception(env) { return None; }
            set_item(env, list, i, byte_array);
            jni_delete_local_ref(env, byte_array);
            if jni_clear_exception(env) { return None; }
        }
        Some(list)
    }
}

pub(in crate::platform::android) fn native_methods() -> [JNINativeMethod; 2] {
    [
        jni_method(c"nativeShareResult", c"(JLjava/lang/String;)V", native_result as *const () as *mut c_void),
        jni_method(c"nativeReceiveShare", c"(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;[Ljava/lang/String;)V", native_receive as *const () as *mut c_void),
    ]
}

unsafe extern "system" fn native_result(env: *mut JNIEnv, _: jobject, id: jlong, error: jstring) {
    jni_guard((), || {
        // SAFETY: ART supplies a live local string reference or null.
        let result = unsafe { from_jstring(env, error) }.map_or(ShareResult::Shared, ShareResult::Failed);
        if let Some(reply) = REPLIES.with(|replies| replies.borrow_mut().remove(&id)) { reply(result); }
    });
}

unsafe extern "system" fn native_receive(env: *mut JNIEnv, _: jobject, text: jstring, subject: jstring, mime: jstring, uris: jobjectArray, names: jobjectArray) {
    jni_guard((), || {
        let Some(view) = host::view_bridge() else { return };
        // SAFETY: ART supplies valid references for this callback, or null strings.
        let (text, subject, mime, uris, names) = unsafe {
            (from_jstring(env, text), from_jstring(env, subject), from_jstring(env, mime), read_jstring_array(env, uris), read_jstring_array(env, names))
        };
        let files = uris.into_iter().zip(names).filter(|(uri, _)| uri.starts_with("content://")).map(|(uri, name)| {
            crate::FileHandle::from_provider(document_name(&name, &uri), Document::new(Arc::clone(&view), uri))
        }).collect();
        INBOX.receive(SharedContent { text, subject, mime, files });
    });
}
