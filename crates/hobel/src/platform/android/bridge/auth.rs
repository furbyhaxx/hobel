use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use jni_sys::{JNIEnv, JNINativeMethod, jint, jlong, jobject, jstring, jvalue};

use crate::auth_session::{AuthSessionRequest, AuthSessionResult};

use super::{from_jstring, jni_clear_exception, jni_delete_local_ref, jni_guard, jni_method, to_jstring};
use crate::platform::android::system_api::with_view;

struct Pending {
    id: jlong,
    request: AuthSessionRequest,
    reply: Box<dyn FnOnce(AuthSessionResult)>,
}

thread_local! {
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
    static NEXT_ID: Cell<jlong> = const { Cell::new(0) };
}

pub(crate) fn open(request: AuthSessionRequest, reply: impl FnOnce(AuthSessionResult) + 'static) {
    if PENDING.with(|slot| slot.borrow().is_some()) {
        reply(AuthSessionResult::Failed("an authorization session is already open".into()));
        return;
    }
    let id = NEXT_ID.with(|next| { next.set(next.get().wrapping_add(1)); next.get() });
    let url = request.url().to_owned();
    PENDING.with(|slot| slot.replace(Some(Pending { id, request, reply: Box::new(reply) })));
    let posted = with_view(|m| m.auth, |env, obj, method| {
        // SAFETY: with_view supplies the live HobelView and the method matches the argument types.
        unsafe {
            let call = (**env).CallBooleanMethodA?;
            let url = to_jstring(env, &url)?;
            let args = [jvalue { j: id }, jvalue { l: url }];
            let posted = call(env, obj, method, args.as_ptr()) != 0;
            jni_delete_local_ref(env, url);
            Some(!jni_clear_exception(env) && posted)
        }
    });
    match posted {
        Some(true) => {}
        Some(false) => finish(id, AuthSessionResult::Failed("could not post Android auth session".into())),
        None => finish(id, AuthSessionResult::Unsupported),
    }
}

pub(in crate::platform::android) fn receive(url: &str) -> bool {
    let pending = PENDING.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.as_ref().is_some_and(|p| p.request.matches_callback(url)) { slot.take() } else { None }
    });
    if let Some(pending) = pending {
        (pending.reply)(AuthSessionResult::CallbackUrl(url.into()));
        true
    } else { false }
}

fn finish(id: jlong, result: AuthSessionResult) {
    let pending = PENDING.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.as_ref().is_some_and(|p| p.id == id) { slot.take() } else { None }
    });
    if let Some(pending) = pending { (pending.reply)(result); }
}

pub(in crate::platform::android) fn native_method() -> JNINativeMethod {
    jni_method(c"nativeAuthSessionResult", c"(JILjava/lang/String;)V", native_result as *const () as *mut c_void)
}

unsafe extern "system" fn native_result(env: *mut JNIEnv, _: jobject, id: jlong, code: jint, message: jstring) {
    jni_guard((), || finish(id, match code {
        1 => AuthSessionResult::Cancelled,
        2 => AuthSessionResult::Unsupported,
        // SAFETY: ART supplies a live string or null.
        _ => AuthSessionResult::Failed(unsafe { from_jstring(env, message) }.unwrap_or_else(|| "Android auth session failed".into())),
    }));
}
