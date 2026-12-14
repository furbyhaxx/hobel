//! JNI callbacks for the framework AutofillManager and its virtual ViewStructure.

use std::ffi::{CStr, c_void};
use std::ptr;

use jni_sys::{JNIEnv, JNINativeMethod, JNI_FALSE, JNI_TRUE, jintArray, jmethodID, jobject, jobjectArray, jvalue};
use zeroize::Zeroizing;

use super::super::autofill::{Event, hints};
use super::super::bridge::{self, LocalRef, jni_clear_exception, jni_delete_local_ref, jni_guard};
use super::super::jni_strings::to_jstring_array;
use super::super::machine::Event as HostEvent;
use super::{HOST, Host, ViewBridge, emit::dispatch};

#[derive(Clone, Copy)]
pub(super) struct Methods {
    add_field: jmethodID,
    entered: jmethodID,
    exited: jmethodID,
    value_changed: jmethodID,
    commit: jmethodID,
}

impl Methods {
    pub(super) fn new(mut get: impl FnMut(&CStr, &CStr) -> jmethodID) -> Option<Self> {
        let methods = Self {
            add_field: get(c"addAutofillField", c"(Landroid/view/ViewStructure;IIIIIIIIZZ[Ljava/lang/String;Ljava/lang/String;)V"),
            entered: get(c"autofillEntered", c"(IIIII)V"),
            exited: get(c"autofillExited", c"(I)V"),
            value_changed: get(c"autofillValueChanged", c"(ILjava/lang/String;)V"),
            commit: get(c"autofillCommit", c"()V"),
        };
        (![methods.add_field, methods.entered, methods.exited, methods.value_changed, methods.commit]
            .iter().any(|method| method.is_null())).then_some(methods)
    }
}

pub(super) fn native_methods() -> [JNINativeMethod; 2] {
    [
        bridge::jni_method(c"nativeProvideAutofillStructure", c"(Landroid/view/ViewStructure;)V", provide_structure as *const () as *mut c_void),
        bridge::jni_method(c"nativeApplyAutofill", c"([I[Ljava/lang/String;)V", apply as *const () as *mut c_void),
    ]
}

pub(super) struct Pending {
    view: LocalRef,
    methods: Methods,
    events: Vec<Event>,
}

impl Pending {
    pub(super) fn new(env: *mut JNIEnv, host: &Host, events: Vec<Event>) -> Option<Self> {
        if events.is_empty() { return None; }
        let bridge = host.bridge.lock().unwrap_or_else(|e| e.into_inner());
        let bridge = bridge.as_ref()?;
        // SAFETY: `env` is the UI thread's live environment and the bridge holds the global ref.
        let view = unsafe { LocalRef::promote(env, bridge.obj) }?;
        Some(Self { view, methods: bridge.autofill, events })
    }

    pub(super) fn dispatch(self, env: *mut JNIEnv) {
        let view = self.view.obj();
        // SAFETY: `env` is the UI thread's live environment and `view` is our local ref. Each
        // argument list matches the registered Java method's signature.
        unsafe {
            for event in self.events {
                match event {
                    Event::Enter(id, [left, top, right, bottom]) => call(env, view, self.methods.entered,
                        &[jvalue { i: id }, jvalue { i: left }, jvalue { i: top }, jvalue { i: right }, jvalue { i: bottom }]),
                    Event::Exit(id) => call(env, view, self.methods.exited, &[jvalue { i: id }]),
                    Event::ValueChanged(id, value) => {
                        if let Some(jtext) = bridge::to_jstring(env, &value) {
                            call(env, view, self.methods.value_changed, &[jvalue { i: id }, jvalue { l: jtext }]);
                            jni_delete_local_ref(env, jtext);
                        }
                    }
                    Event::Commit => call(env, view, self.methods.commit, &[]),
                }
            }
        }
    }
}

unsafe fn call(env: *mut JNIEnv, view: jobject, method: jmethodID, args: &[jvalue]) {
    // SAFETY: the caller supplies a valid JNI environment, view, method and matching arguments.
    unsafe {
        if let Some(invoke) = (**env).CallVoidMethodA {
            invoke(env, view, method, args.as_ptr());
            jni_clear_exception(env);
        }
    }
}

fn with_current_bridge<T>(env: *mut JNIEnv, view: jobject, host: &Host, f: impl FnOnce(&ViewBridge) -> T) -> Option<T> {
    let bridge = host.bridge.lock().unwrap_or_else(|e| e.into_inner());
    let bridge = bridge.as_ref()?;
    // SAFETY: `env` and `view` come from the JVM; `bridge.obj` is live under the lock.
    let current = unsafe { (**env).IsSameObject?(env, view, bridge.obj) == JNI_TRUE };
    current.then(|| f(bridge))
}

unsafe extern "system" fn provide_structure(env: *mut JNIEnv, view: jobject, structure: jobject) {
    jni_guard((), || {
        let snapshot = HOST.with(|slot| {
            let slot = slot.try_borrow().ok()?;
            let host = slot.as_ref()?;
            with_current_bridge(env, view, host, |bridge| {
                let snapshot = &host.autofill.snapshot;
                (bridge.autofill.add_field, snapshot.focused, snapshot.fields.clone())
            })
        });
        let Some((method, focused, fields)) = snapshot else { return };
        let Ok(count) = i32::try_from(fields.len()) else { return };
        // SAFETY: ART supplied the UI thread's environment, view and structure. All temporary
        // Java refs are released per field, outside the HOST borrow.
        unsafe {
            for (index, field) in (0..count).zip(fields) {
                let Some(hints) = to_jstring_array(env, hints(field.target.hint).iter().copied()) else { break };
                let Some(value) = bridge::to_jstring(env, &field.value) else {
                    jni_delete_local_ref(env, hints);
                    break;
                };
                let [left, top, right, bottom] = field.bounds;
                call(env, view, method, &[
                    jvalue { l: structure }, jvalue { i: index }, jvalue { i: count }, jvalue { i: field.id },
                    jvalue { i: left }, jvalue { i: top }, jvalue { i: right }, jvalue { i: bottom }, jvalue { i: field.input_type },
                    jvalue { z: if focused.is_some_and(|(id, _)| id == field.id) { JNI_TRUE } else { JNI_FALSE } },
                    jvalue { z: if field.visible_bounds.is_some() { JNI_TRUE } else { JNI_FALSE } },
                    jvalue { l: hints }, jvalue { l: value },
                ]);
                jni_delete_local_ref(env, value);
                jni_delete_local_ref(env, hints);
            }
        }
    });
}

unsafe extern "system" fn apply(env: *mut JNIEnv, view: jobject, ids: jintArray, values: jobjectArray) {
    jni_guard((), || {
        // SAFETY: `env` and both arrays are live JVM arguments on the UI thread.
        let Some(values) = (unsafe { read_values(env, ids, values) }) else { return };
        let accepted = HOST.with(|slot| {
            let Ok(mut slot) = slot.try_borrow_mut() else { return false };
            let Some(host) = slot.as_mut() else { return false };
            if with_current_bridge(env, view, host, |_| ()).is_none() { return false; }
            host.stack.apply_autofill(&host.autofill, values)
        });
        if accepted {
            dispatch(env, view, HostEvent::Wake, ptr::null_mut());
        }
    });
}

unsafe fn read_values(env: *mut JNIEnv, ids: jintArray, values: jobjectArray) -> Option<Vec<(i32, Zeroizing<String>)>> {
    if ids.is_null() || values.is_null() { return None; }
    // SAFETY: the method signature guarantees array element types. Validate their lengths before
    // copying, and release every local string reference after decoding it.
    unsafe {
        let len = (**env).GetArrayLength?;
        let copy_ids = (**env).GetIntArrayRegion?;
        let get_value = (**env).GetObjectArrayElement?;
        let count = len(env, ids);
        if count <= 0 || count != len(env, values) { return None; }
        let mut virtual_ids = vec![0; count as usize];
        copy_ids(env, ids, 0, count, virtual_ids.as_mut_ptr());
        if jni_clear_exception(env) { return None; }
        let mut fills = Vec::with_capacity(virtual_ids.len());
        for (index, id) in (0..count).zip(virtual_ids) {
            let raw = get_value(env, values, index);
            if jni_clear_exception(env) { return None; }
            let text = bridge::from_jstring(env, raw);
            jni_delete_local_ref(env, raw);
            fills.push((id, Zeroizing::new(text?)));
        }
        Some(fills)
    }
}
