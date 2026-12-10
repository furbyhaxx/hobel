use std::ffi::c_void;
use std::ptr;
use std::sync::OnceLock;

use jni_sys::{JNIEnv, jboolean, jclass, jint, jmethodID, jvalue};

use crate::background::{BackgroundError, BackgroundTask};

use super::{jni_clear_exception, jni_delete_global_ref, jni_delete_local_ref, jni_guard, jni_method, register_natives, with_jni_env};

struct Scheduler {
    class: jclass,
    schedule: jmethodID,
    cancel: jmethodID,
}

// SAFETY: The class is kept as a global ref; method IDs stay valid for its lifetime.
unsafe impl Send for Scheduler {}
// SAFETY: Each thread calls with its own attached JNIEnv.
unsafe impl Sync for Scheduler {}

static SCHEDULER: OnceLock<Scheduler> = OnceLock::new();

pub(in crate::platform::android) fn register(env: *mut JNIEnv) {
    let methods = [
        jni_method(c"nativeBootstrap", c"()V", native_bootstrap as *const () as *mut c_void),
        jni_method(c"nativeRun", c"(I)Z", native_run as *const () as *mut c_void),
    ];
    let name = c"dev/hobel/HobelJobService";
    // SAFETY: JNI_OnLoad provides a live JNIEnv and the descriptors match the Kotlin class.
    unsafe {
        if !register_natives(env, name, &methods) { return; }
        let (Some(find), Some(get), Some(global)) = ((**env).FindClass, (**env).GetStaticMethodID, (**env).NewGlobalRef) else { return };
        let local = find(env, name.as_ptr());
        if jni_clear_exception(env) || local.is_null() { return; }
        let schedule = get(env, local, c"schedule".as_ptr(), c"(IJIZZ)I".as_ptr());
        jni_clear_exception(env);
        let cancel = get(env, local, c"cancel".as_ptr(), c"(I)I".as_ptr());
        jni_clear_exception(env);
        let class = if schedule.is_null() || cancel.is_null() { ptr::null_mut() } else { global(env, local) };
        jni_delete_local_ref(env, local);
        if jni_clear_exception(env) || class.is_null() { return; }
        if let Err(duplicate) = SCHEDULER.set(Scheduler { class, schedule, cancel }) {
            jni_delete_global_ref(env, duplicate.class);
        }
    }
}

fn call(select: impl FnOnce(&Scheduler) -> jmethodID, args: &[jvalue]) -> Result<(), BackgroundError> {
    let scheduler = SCHEDULER.get().ok_or(BackgroundError::Unsupported)?;
    let result = with_jni_env(|env| {
        // SAFETY: Callers supply the arguments matching the selected descriptor.
        unsafe {
            let call = (**env).CallStaticIntMethodA?;
            let code = call(env, scheduler.class, select(scheduler), args.as_ptr());
            Some(if jni_clear_exception(env) { 2 } else { code })
        }
    }).flatten().ok_or(BackgroundError::Unsupported)?;
    match result {
        0 => Ok(()),
        1 => Err(BackgroundError::Unsupported),
        _ => Err(BackgroundError::Failed("Android JobScheduler rejected the operation".into())),
    }
}

pub(crate) fn schedule(id: i32, interval_ms: i64, task: BackgroundTask) -> Result<(), BackgroundError> {
    call(|s| s.schedule, &[
        jvalue { i: id }, jvalue { j: interval_ms }, jvalue { i: if task.require_unmetered { 2 } else { task.require_network.into() } },
        jvalue { z: task.require_charging.into() },
        jvalue { z: task.persisted.into() },
    ])
}

pub(crate) fn cancel(id: i32) -> Result<(), BackgroundError> {
    call(|s| s.cancel, &[jvalue { i: id }])
}

unsafe extern "system" fn native_bootstrap(_: *mut JNIEnv, _: jclass) {
    jni_guard((), super::super::host::start_for_background);
}

unsafe extern "system" fn native_run(_: *mut JNIEnv, _: jclass, id: jint) -> jboolean {
    jni_guard(0, || u32::try_from(id).ok().is_some_and(crate::background::run_android).into())
}
