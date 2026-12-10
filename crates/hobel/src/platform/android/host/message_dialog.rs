//! Connects the asynchronous native dialog to its UI-thread Rust callback.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{CStr, c_void};
use std::ptr;
use std::sync::{Mutex, Weak};

use jni_sys::{JNI_OK, JNI_TRUE, JNIEnv, JNINativeMethod, jint, jlong, jobject, jvalue};

use crate::message_dialog::android::Request;
use crate::platform::android::bridge::{self, LocalRef, jni_clear_exception, jni_guard, jni_method};
use crate::platform::android::jni_strings::to_jstring_array;

use super::ViewBridge;

pub(super) const POST_SIGNATURE: &CStr = c"(JLjava/lang/String;Ljava/lang/String;Z[Ljava/lang/String;[II)Z";
const UNSUPPORTED: jint = -2;

type Completion = Box<dyn FnOnce(Option<jint>)>;
thread_local! {
    // A dialog can be requested while a Hobel input handler holds the host borrow.
    static VIEW: RefCell<Weak<Mutex<Option<ViewBridge>>>> = const { RefCell::new(Weak::new()) };
    static NEXT_ID: Cell<jlong> = const { Cell::new(0) };
    static PENDING: RefCell<HashMap<jlong, Completion>> = RefCell::new(HashMap::new());
}

pub(super) fn register_view(view: Weak<Mutex<Option<ViewBridge>>>) {
    VIEW.with(|slot| slot.replace(view));
}

pub(super) fn native_method() -> JNINativeMethod {
    jni_method(c"nativeMessageDialogResult", c"(JI)V", native_result as *const () as *mut c_void)
}

unsafe extern "system" fn native_result(_: *mut JNIEnv, _: jobject, id: jlong, result: jint) {
    jni_guard((), || finish(id, (result != UNSUPPORTED).then_some(result)));
}

fn finish(id: jlong, result: Option<jint>) {
    if let Some(callback) = PENDING.with(|pending| pending.borrow_mut().remove(&id)) {
        callback(result);
    }
}

pub(crate) fn post(request: Request<'_>, callback: impl FnOnce(Option<jint>) + 'static) {
    let Some(view) = VIEW.with(|slot| slot.borrow().upgrade()) else {
        callback(None);
        return;
    };
    let id = NEXT_ID.with(|next| {
        let id = next.get().wrapping_add(1);
        next.set(id);
        id
    });
    PENDING.with(|pending| pending.borrow_mut().insert(id, Box::new(callback)));
    let posted = bridge::with_jni_env(|env| {
        let (view, method) = {
            let guard = view.lock().unwrap_or_else(|e| e.into_inner());
            let target = guard.as_ref()?;
            if target.post_message_dialog.is_null() {
                return None;
            }
            // SAFETY: `target.obj` is live under the lock and `env` belongs to this thread.
            let local = unsafe { LocalRef::promote(env, target.obj) }?;
            (local, target.post_message_dialog)
        };
        // SAFETY: the local view and its method ID are valid JNI handles for this thread.
        unsafe { post_hobel_view(env, view.obj(), method, id, request) }
    }).flatten().unwrap_or(false);
    if !posted {
        finish(id, None);
    }
}

unsafe fn post_hobel_view(
    env: *mut JNIEnv,
    view: jobject,
    method: jni_sys::jmethodID,
    id: jlong,
    request: Request<'_>,
) -> Option<bool> {
    // SAFETY: `env` and the view/method pair are live; arguments match POST_SIGNATURE and the
    // local frame frees all temporary refs on either outcome.
    unsafe {
        let push = (**env).PushLocalFrame?;
        let pop = (**env).PopLocalFrame?;
        let call = (**env).CallBooleanMethodA?;
        if push(env, 8) != JNI_OK {
            jni_clear_exception(env);
            return None;
        }
        let result = (|| {
            let title = bridge::to_jstring(env, request.title)?;
            let body = bridge::to_jstring(env, request.body)?;
            let labels = to_jstring_array(env, request.buttons.iter().map(|b| b.label()))?;
            let slots = bridge::to_jint_array(env, &request.slots)?;
            let args = [
                jvalue { j: id }, jvalue { l: title }, jvalue { l: body },
                jvalue { z: request.caution.into() }, jvalue { l: labels }, jvalue { l: slots },
                jvalue { i: request.default },
            ];
            let posted = call(env, view, method, args.as_ptr());
            Some(!jni_clear_exception(env) && posted == JNI_TRUE)
        })();
        pop(env, ptr::null_mut());
        result
    }
}
