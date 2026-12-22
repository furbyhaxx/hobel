//! `JNI_OnLoad` and every `HobelView` native method, including their `RegisterNatives` table.
//!
//! Each entry point runs app and runtime code, so a panic would unwind into
//! `panic_cannot_unwind` and abort ART; every handler therefore runs inside
//! [`bridge::jni_guard`] and answers with its own fallback if one does.

#![allow(unsafe_code)]

use std::ffi::{CStr, c_void};
use std::ptr;
use std::sync::{Arc, Mutex};

use jni_sys::{
    JNI_ERR, JNI_FALSE, JNI_OK, JNI_TRUE, JNI_VERSION_1_6, JNIEnv, JavaVM, jboolean, jfloat, jint,
    jlong, jobject, jstring,
};

use crate::platform::android::bridge::{self, jni_clear_exception, jni_guard, jni_method};
use crate::platform::android::ime_window::{ImeEdit, ImeWindow};
use crate::platform::android::input::{self, TextInputAction};
use crate::platform::android::machine::Event;
use crate::platform::android::picker::PickAnswer;
use crate::platform::android::selection::{self, Presentation};
use crate::platform::android::{a11y, back, document, haptics, logcat, pointer, selection_jni};
use crate::{Key, KeyEvent};

use super::app_context;
use super::emit::dispatch;
use super::selection::step_selection;
use super::system_api;
use super::{APP_ENTRY, HOST, Host, PENDING_SPECS, ViewBridge};

/// Entry point invoked by `hobel::android_main!` inside `JNI_OnLoad`.
///
/// # Safety
/// `vm` must be the valid `JavaVM*` supplied by ART to `JNI_OnLoad`.
pub unsafe fn jni_on_load(vm: *mut c_void, entry: fn()) -> i32 {
    jni_guard(JNI_ERR, || {
        if vm.is_null() { return JNI_ERR; }
        let vm = vm.cast::<JavaVM>();
        bridge::set_java_vm(vm);
        // A library reload hands over the same entry point; the first one stays.
        APP_ENTRY.set(entry).ok();
        logcat::install();

        let mut env_ptr: *mut c_void = ptr::null_mut();
        // SAFETY: `vm` is non-null and valid per caller contract; `GetEnv` writes into `env_ptr`.
        let rc = unsafe {
            let Some(get_env) = (**vm).GetEnv else { return JNI_ERR };
            get_env(vm, &mut env_ptr, JNI_VERSION_1_6)
        };
        if rc != JNI_OK || env_ptr.is_null() { return JNI_ERR; }
        let env = env_ptr.cast::<JNIEnv>();

        let mut methods = vec![
            jni_method(c"nativeInit", c"(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V", native_init as *const () as *mut c_void),
            jni_method(c"nativeStartDevReload", c"(ZILjava/lang/String;)V", native_start_dev_reload as *const () as *mut c_void),
            jni_method(c"nativeStartInspector", c"(ZILjava/lang/String;)V", native_start_inspector as *const () as *mut c_void),
            jni_method(c"nativeInspectWake", c"()V", native_inspect_wake as *const () as *mut c_void),
            jni_method(c"nativeSurfaceCreated", c"(Landroid/view/Surface;IIFZZ)Z", native_surface_created as *const () as *mut c_void),
            jni_method(c"nativeSurfaceChanged", c"(IIF)V", native_surface_changed as *const () as *mut c_void),
            jni_method(c"nativeSurfaceDestroyed", c"()V", native_surface_destroyed as *const () as *mut c_void),
            jni_method(c"nativeFrame", c"(J)V", native_frame as *const () as *mut c_void),
            jni_method(c"nativeInsets", c"(IIIIIF)V", native_insets as *const () as *mut c_void),
            jni_method(c"nativeDarkMode", c"(Z)V", native_dark_mode as *const () as *mut c_void),
            jni_method(c"nativeResume", c"()V", native_resume as *const () as *mut c_void),
            jni_method(c"nativePause", c"()V", native_pause as *const () as *mut c_void),
            jni_method(c"nativeBack", c"()Z", native_back as *const () as *mut c_void),
            jni_method(c"nativeCanHandleBack", c"()Z", native_can_handle_back as *const () as *mut c_void),
            jni_method(c"nativeBackGesture", c"(IFI)Z", native_back_gesture as *const () as *mut c_void),
            jni_method(c"nativePointer", c"(IFFIII)V", native_pointer as *const () as *mut c_void),
            jni_method(c"nativeWheel", c"(FFFFFFI)V", native_wheel as *const () as *mut c_void),
            jni_method(c"nativeTouch", c"(IIIIFFFFFJ)V", native_touch as *const () as *mut c_void),
            jni_method(c"nativeTouchBatch", c"(III[I[F[J)V", native_touch_batch as *const () as *mut c_void),
            jni_method(c"nativeLongPressTimeout", c"(I)V", native_long_press_timeout as *const () as *mut c_void),
            jni_method(c"nativeWake", c"()V", native_wake as *const () as *mut c_void),
            jni_method(c"nativeDestroy", c"()V", native_destroy as *const () as *mut c_void),
            jni_method(c"nativeFilePickResult", c"(J[Ljava/lang/String;[Ljava/lang/String;)V", document::native_file_pick_result as *const () as *mut c_void),
            jni_method(c"nativeFilePickCancelled", c"(J)V", document::native_file_pick_cancelled as *const () as *mut c_void),
            jni_method(c"nativeFilePickError", c"(JLjava/lang/String;)V", document::native_file_pick_error as *const () as *mut c_void),
            jni_method(c"nativeLocalesChanged", c"(Ljava/lang/String;)V", app_context::native_locales_changed as *const () as *mut c_void),
            jni_method(c"nativeOpenUrl", c"(Ljava/lang/String;)Z", super::super::links::native_open_url as *const () as *mut c_void),
            jni_method(c"nativeAttachMediaContext", c"(Landroid/content/Context;)V", native_attach_media_context as *const () as *mut c_void),
        ];
        methods.extend(input::jni::native_methods());
        methods.extend(super::autofill::native_methods());
        methods.extend(a11y::native_methods());
        methods.extend(selection_jni::native_methods());
        methods.extend(super::preferences_jni::native_methods());
        methods.push(super::message_dialog::native_method());
        methods.extend(system_api::native_methods());
        methods.push(bridge::auth::native_method());
        methods.extend(bridge::sharing::native_methods());
        methods.push(document::tree::native_method());

        // SAFETY: `env` is a valid JNIEnv for the thread running `JNI_OnLoad`.
        if !unsafe { bridge::register_natives(env, c"dev/hobel/HobelView", &methods) } {
            return JNI_ERR;
        }
        // SAFETY: `env` is a valid JNIEnv; missing `HobelClipboard` class is handled non-fatally.
        unsafe { bridge::register_clipboard_natives(env) };
        // SAFETY: `env` is this thread's live JNI environment during `JNI_OnLoad`.
        unsafe { hobel_notify::android::register_jni(env) };
        // SAFETY: `env` is this thread's live JNI environment during `JNI_OnLoad`.
        unsafe { hobel_media::session::android::register_jni(env.cast()) };
        crate::platform::android::permissions::register(env);
        bridge::device_requests::register(env);
        bridge::jobs::register(env);
        bridge::requests::register(env);
        system_api::register_connectivity(env);
        crate::credentials::android::register(env);
        JNI_VERSION_1_6
    })
}

unsafe extern "system" fn native_attach_media_context(env: *mut JNIEnv, _: jobject, context: jobject) {
    jni_guard((), || {
        // SAFETY: ART supplies this thread's environment and a live Android application Context.
        unsafe { hobel_media::audio::route::android::register_jni(env.cast(), context.cast()) };
    });
}

unsafe fn build_view_bridge(env: *mut JNIEnv, view: jobject) -> Option<ViewBridge> {
    // SAFETY: `env` and `view` are valid JNI handles passed to `nativeInit`.
    unsafe {
        let get_class = (**env).GetObjectClass?;
        let new_global = (**env).NewGlobalRef?;
        let cls = get_class(env, view);
        if cls.is_null() {
            jni_clear_exception(env);
            return None;
        }
        // `method_id` clears each failed lookup's exception before the next lookup runs.
        let get_method = |name: &CStr, sig: &CStr| bridge::method_id(env, cls, name, sig);
        let schedule_frame = get_method(c"scheduleFrame", c"()V");
        let cancel_frame = get_method(c"cancelFrame", c"()V");
        let schedule_wake_after = get_method(c"scheduleWakeAfter", c"(J)V");
        let post_wake = get_method(c"postWake", c"()V");
        #[cfg(any(debug_assertions, feature = "tooling"))]
        let post_inspect_wake = get_method(c"postInspectWake", c"()V");
        let perform_haptic = get_method(c"performHaptic", c"(I)V");
        let set_ime_state = get_method(c"setImeState", c"(ZZII)V");
        let update_ime_selection = get_method(c"updateImeSelection", c"(IIII)V");
        let autofill = super::autofill::Methods::new(get_method);
        let schedule_a11y_wake_after = get_method(c"scheduleA11yWakeAfter", c"(JJ)V");
        let cancel_a11y_wake = get_method(c"cancelA11yWake", c"()V");
        let start_document_pick = get_method(
            c"startDocumentPick",
            c"(JIZLjava/lang/String;Ljava/lang/String;[Ljava/lang/String;)V",
        );
        let open_document_fd =
            get_method(c"openDocumentFd", c"(Ljava/lang/String;Ljava/lang/String;)I");
        let list_document_tree = get_method(c"listDocumentTree", c"(Ljava/lang/String;)[Ljava/lang/String;");
        if schedule_frame.is_null()
            || cancel_frame.is_null()
            || schedule_wake_after.is_null()
            || post_wake.is_null()
            || perform_haptic.is_null()
            || set_ime_state.is_null()
            || update_ime_selection.is_null()
            || schedule_a11y_wake_after.is_null()
            || cancel_a11y_wake.is_null()
            || start_document_pick.is_null()
            || open_document_fd.is_null()
            || autofill.is_none()
        {
            if let Some(del) = (**env).DeleteLocalRef { del(env, cls); }
            return None;
        }
        let open_url = get_method(c"openUrl", c"(Ljava/lang/String;)Ljava/lang/String;");
        let share_text = get_method(
            c"shareText",
            c"(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        );
        let install_apk = get_method(c"installApk", c"(Ljava/lang/String;)Ljava/lang/String;");
        let get_clipboard = get_method(c"getClipboard", c"()Ldev/hobel/HobelClipboard;");
        let update_selection_ui = get_method(c"updateSelectionUi", selection_jni::UPDATE_SELECTION_UI_SIG);
        let check_spelling = get_method(c"checkSpelling", c"(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;");
        let add_to_dictionary = get_method(c"addToDictionary", c"(Ljava/lang/String;)V");
        let set_surface_translucent = get_method(c"setSurfaceTranslucent", c"(Z)V");
        let post_message_dialog = get_method(c"postMessageDialog", super::message_dialog::POST_SIGNATURE);
        let system_api = system_api::Methods::new(get_method);
        if let Some(del) = (**env).DeleteLocalRef { del(env, cls); }
        if !open_url.is_null() || !share_text.is_null() || !install_apk.is_null() {
            bridge::set_link_target(env, view, open_url, share_text, install_apk);
        }
        if !get_clipboard.is_null() { bridge::init_clipboard(env, view, get_clipboard); }
        let global = new_global(env, view);
        if global.is_null() {
            jni_clear_exception(env);
            return None;
        }
        let api_level = haptics::read_sdk_int(env);
        Some(ViewBridge {
            obj: global,
            schedule_frame,
            cancel_frame,
            schedule_wake_after,
            post_wake,
            #[cfg(any(debug_assertions, feature = "tooling"))]
            post_inspect_wake,
            perform_haptic,
            set_ime_state,
            update_ime_selection,
            autofill: autofill?,
            schedule_a11y_wake_after,
            cancel_a11y_wake,
            api_level,
            start_document_pick,
            open_document_fd,
            list_document_tree,
            update_selection_ui,
            check_spelling,
            add_to_dictionary,
            set_surface_translucent,
            post_message_dialog,
            system_api,
        })
    }
}

pub(crate) fn deliver_file_pick_from_jni(env: *mut JNIEnv, id: u64, answer: PickAnswer) {
    HOST.with(|slot| {
        if let Some(host) = slot.borrow_mut().as_mut() {
            host.stack.deliver_file_pick(id, answer, &host.bridge);
        }
    });
    let _ = dispatch(env, ptr::null_mut(), Event::Wake, ptr::null_mut());
}

pub(crate) fn deliver_text_input(env: *mut JNIEnv, action: TextInputAction) -> bool {
    let accepted = HOST.with(|slot| {
        let mut borrow = slot.borrow_mut();
        let Some(host) = borrow.as_mut() else { return false };
        if host.state.destroyed { return false; }
        host.stack.text_input(action)
    });
    if accepted { let _ = dispatch(env, ptr::null_mut(), Event::Wake, ptr::null_mut()); }
    accepted
}

pub(crate) fn deliver_ime_edit(env: *mut JNIEnv, edit: ImeEdit) -> bool {
    let accepted = HOST.with(|slot| {
        let mut borrow = slot.borrow_mut();
        let Some(host) = borrow.as_mut() else { return false };
        if host.state.destroyed { return false; }
        host.stack.ime_edit(edit)
    });
    if accepted { let _ = dispatch(env, ptr::null_mut(), Event::Wake, ptr::null_mut()); }
    accepted
}

pub(crate) fn query_ime_window<R>(f: impl FnOnce(&ImeWindow) -> R) -> Option<R> {
    HOST.with(|slot| {
        let borrow = slot.borrow();
        let host = borrow.as_ref()?;
        if host.state.destroyed { return None; }
        Some(f(host.stack.ime_window()?))
    })
}

pub(crate) fn deliver_key_up(env: *mut JNIEnv, event: KeyEvent) -> bool {
    let (consumed, needs_frame) = HOST.with(|slot| {
        let mut borrow = slot.borrow_mut();
        let Some(host) = borrow.as_mut() else { return (false, false) };
        if host.state.destroyed { return (false, false) };
        if matches!(event.key, Key::Media(_)) && !host.stack.media_keys() { return (false, false); }
        (true, host.stack.key_up(event))
    });
    if needs_frame { let _ = dispatch(env, ptr::null_mut(), Event::Wake, ptr::null_mut()); }
    consumed
}

unsafe extern "system" fn native_init(
    env: *mut JNIEnv,
    this: jobject,
    files: jstring,
    cache: jstring,
    no_backup_files: jstring,
    downloads: jstring,
    locales: jstring,
) {
    jni_guard((), || {
        // SAFETY: `env` and `this` are valid JNI handles for `HobelView`.
        let Some(bridge) = (unsafe { build_view_bridge(env, this) }) else {
            eprintln!("hobel: failed to bind dev.hobel.HobelView JNI callbacks");
            return;
        };
        // SAFETY: all strings are live references passed by `HobelView`, or null if unavailable.
        unsafe { app_context::register(env, files, cache, no_backup_files, downloads, locales) };
        HOST.with(|slot| {
            if let Some(mut old) = slot.borrow_mut().take() { old.shutdown(env); }
            let mut host = Host::new(bridge);
            PENDING_SPECS.with(|pending| {
                if let Some(specs) = pending.borrow_mut().take() {
                    host.stack.set_initial(specs);
                }
            });
            *slot.borrow_mut() = Some(host);
        });
        crate::video::enable_playback();
        if let Some(entry) = APP_ENTRY.get() { entry(); }
        let pending_translucent = HOST.with(|slot| {
            let mut borrow = slot.borrow_mut();
            let host = borrow.as_mut()?;
            let _ = host.stack.pump();
            host.take_surface_translucent_sync(env)
        });
        if let Some((obj, method, translucent)) = pending_translucent {
            // SAFETY: `env` is the UI thread's `JNIEnv*`, `obj` is an owned local ref, and `HOST`
            // is not borrowed.
            unsafe { bridge::call_void_bool(env, obj.obj(), method, translucent) };
        }
        system_api::sync_bars_appearance();
    })
}

unsafe extern "system" fn native_start_dev_reload(
    _env: *mut JNIEnv,
    _: jobject,
    _debuggable: jboolean,
    _port: jint,
    _token: jstring,
) {
    #[cfg(debug_assertions)]
    jni_guard((), || {
        if _debuggable != JNI_TRUE {
            return;
        }
        let Ok(port) = u16::try_from(_port) else { return };
        // SAFETY: the string and environment belong to this call on the Android UI thread.
        if let Some(secret) = unsafe { bridge::from_jstring(_env, _token) } {
            crate::app::mobile_reload::set_android(port, secret);
        }
    });
}

unsafe extern "system" fn native_start_inspector(
    _env: *mut JNIEnv,
    _: jobject,
    _debuggable: jboolean,
    _port: jint,
    _token: jstring,
) {
    #[cfg(any(debug_assertions, feature = "tooling"))]
    jni_guard((), || {
        if _debuggable != JNI_TRUE {
            return;
        }
        // SAFETY: the string and environment belong to this call on the Android UI thread.
        let token = unsafe { bridge::from_jstring(_env, _token) };
        let Some(config) = super::super::inspect::config(true, _port, token) else {
            return;
        };
        HOST.with(|slot| {
            let mut borrow = slot.borrow_mut();
            let Some(host) = borrow.as_mut() else { return };
            let bridge = Arc::clone(&host.bridge);
            host.stack
                .start_inspector(config, move || super::emit::post_inspect_wake(&bridge));
        });
    });
}

unsafe extern "system" fn native_inspect_wake(_env: *mut JNIEnv, _this: jobject) {
    #[cfg(any(debug_assertions, feature = "tooling"))]
    jni_guard((), || {
        let redraw = HOST.with(|slot| {
            slot.borrow_mut()
                .as_mut()
                .is_some_and(|host| host.stack.inspect_request())
        });
        if redraw {
            let _ = dispatch(_env, _this, Event::Wake, ptr::null_mut());
        }
    });
}

unsafe extern "system" fn native_surface_created(
    env: *mut JNIEnv, this: jobject, surface: jobject, width: jint, height: jint, density: jfloat, dark: jboolean,
    display_wide_color: jboolean,
) -> jboolean {
    jni_guard(JNI_FALSE, || {
        if surface.is_null() { return JNI_FALSE; }
        // SAFETY: `env` and `surface` are valid JNI handles for `android.view.Surface`.
        let win = unsafe { ndk_sys::ANativeWindow_fromSurface(env, surface) };
        if win.is_null() {
            eprintln!("hobel: ANativeWindow_fromSurface returned null");
            return JNI_FALSE;
        }
        super::with_host_mut(|host| host.display_wide_color = display_wide_color != JNI_FALSE);
        let _ = dispatch(
            env,
            this,
            Event::SurfaceCreated {
                width_px: width.max(0) as u32,
                height_px: height.max(0) as u32,
                scale: density,
                dark: dark != JNI_FALSE,
            },
            win,
        );
        if super::with_host_mut(|host| host.surface.as_ref().is_some_and(|surface| surface.wide_color())) == Some(true) {
            JNI_TRUE
        } else {
            JNI_FALSE
        }
    })
}

unsafe extern "system" fn native_surface_changed(
    env: *mut JNIEnv, this: jobject, width: jint, height: jint, density: jfloat,
) {
    jni_guard((), || {
        let _ = dispatch(
            env,
            this,
            Event::SurfaceChanged { width_px: width.max(0) as u32, height_px: height.max(0) as u32, scale: density },
            ptr::null_mut(),
        );
    })
}

unsafe extern "system" fn native_surface_destroyed(env: *mut JNIEnv, this: jobject) {
    jni_guard((), || {
        let _ = dispatch(env, this, Event::SurfaceDestroyed, ptr::null_mut());
    })
}

unsafe extern "system" fn native_frame(env: *mut JNIEnv, this: jobject, frame_time_nanos: jlong) {
    jni_guard((), || {
        HOST.with(|slot| {
            if let Some(host) = slot.borrow_mut().as_mut() {
                host.pending_frame_time_nanos = frame_time_nanos;
            }
        });
        let _ = dispatch(env, this, Event::Frame, ptr::null_mut());
    })
}

unsafe extern "system" fn native_insets(
    env: *mut JNIEnv, this: jobject, top: jint, right: jint, bottom: jint, left: jint, ime_bottom: jint, density: jfloat,
) {
    jni_guard((), || {
        let _ = dispatch(
            env,
            this,
            Event::InsetsChanged { safe_area_px: [top, right, bottom, left], keyboard_px: ime_bottom, scale: density },
            ptr::null_mut(),
        );
    })
}

unsafe extern "system" fn native_dark_mode(env: *mut JNIEnv, this: jobject, dark: jboolean) {
    jni_guard((), || {
        let _ = dispatch(env, this, Event::DarkModeChanged(dark != JNI_FALSE), ptr::null_mut());
    })
}

unsafe extern "system" fn native_resume(env: *mut JNIEnv, this: jobject) {
    jni_guard((), || {
        hobel_spell::android::invalidate();
        let _ = dispatch(env, this, Event::Resumed, ptr::null_mut());
    })
}

unsafe extern "system" fn native_pause(env: *mut JNIEnv, this: jobject) {
    jni_guard((), || {
        HOST.with(|slot| {
            if let Some(host) = slot.borrow_mut().as_mut() {
                let _ = host.stack.take_haptics();
            }
        });
        let _ = dispatch(env, this, Event::Paused, ptr::null_mut());
    })
}

unsafe extern "system" fn native_back(env: *mut JNIEnv, this: jobject) -> jboolean {
    jni_guard(JNI_FALSE, || {
        if dispatch(env, this, Event::BackPressed, ptr::null_mut()) { JNI_TRUE } else { JNI_FALSE }
    })
}

unsafe extern "system" fn native_can_handle_back(_: *mut JNIEnv, _: jobject) -> jboolean {
    jni_guard(JNI_FALSE, || HOST.with(|slot| {
        let Ok(host) = slot.try_borrow() else { return JNI_FALSE };
        if host.as_ref().is_some_and(|h| h.state.back.tracking() || h.stack.can_handle_back()) {
            JNI_TRUE
        } else {
            JNI_FALSE
        }
    }))
}

unsafe extern "system" fn native_back_gesture(
    env: *mut JNIEnv,
    this: jobject,
    phase: jint,
    progress: jfloat,
    edge: jint,
) -> jboolean {
    jni_guard(JNI_FALSE, || {
        let edge = crate::BackEdge::from_android(edge);
        let event = match phase {
            0 => back::Event::Start { progress, edge },
            1 => back::Event::Progress { progress, edge },
            2 => back::Event::Cancel,
            3 => back::Event::Commit,
            _ => return JNI_FALSE,
        };
        if dispatch(env, this, Event::BackGesture(event), ptr::null_mut()) { JNI_TRUE } else { JNI_FALSE }
    })
}

unsafe extern "system" fn native_pointer(
    env: *mut JNIEnv, this: jobject, action: jint, x: jfloat, y: jfloat, buttons: jint, changed: jint, meta: jint,
) {
    jni_guard((), || {
        let event = pointer::Event::Motion { action, buttons, changed, at: (x, y), mods: input::map_mods(meta) };
        dispatch(env, this, Event::Pointer(event), ptr::null_mut());
    })
}

unsafe extern "system" fn native_wheel(
    env: *mut JNIEnv, this: jobject, x: jfloat, y: jfloat, horizontal: jfloat, vertical: jfloat,
    horizontal_factor: jfloat, vertical_factor: jfloat, meta: jint,
) {
    jni_guard((), || {
        let event = pointer::Event::Wheel {
            at: (x, y), axes: (horizontal, vertical), factors: (horizontal_factor, vertical_factor), mods: input::map_mods(meta),
        };
        dispatch(env, this, Event::Pointer(event), ptr::null_mut());
    })
}

unsafe extern "system" fn native_touch(
    env: *mut JNIEnv, this: jobject, action: jint, flags: jint, pointer_id: jint, tool_type: jint,
    x_px: jfloat, y_px: jfloat, pressure: jfloat, tilt: jfloat, orientation: jfloat, time_ms: jlong,
) {
    jni_guard((), || {
        let sample = crate::platform::android::touch::sample(tool_type, pressure, tilt, orientation);
        let _ = dispatch(env, this, Event::Touch { action, flags, pointer_id, x_px, y_px, time_ms, sample }, ptr::null_mut());
    })
}

unsafe extern "system" fn native_touch_batch(
    env: *mut JNIEnv,
    this: jobject,
    action: jint,
    flags: jint,
    count: jint,
    ids_and_tools: jni_sys::jintArray,
    axes: jni_sys::jfloatArray,
    times_ms: jni_sys::jlongArray,
) {
    jni_guard((), || {
        const AXES: usize = 5;
        if count <= 0 || count > jint::MAX / AXES as jint || ids_and_tools.is_null() || axes.is_null() || times_ms.is_null() {
            return;
        }
        let n = count as usize;
        // SAFETY: live UI-thread JNI references; each buffer holds the full requested region.
        let (ids, values, times) = unsafe {
            let Some(get_ints) = (**env).GetIntArrayRegion else { return };
            let Some(get_floats) = (**env).GetFloatArrayRegion else { return };
            let Some(get_longs) = (**env).GetLongArrayRegion else { return };
            let mut ids = vec![[0i32; 2]; n];
            let mut values = vec![[0f32; AXES]; n];
            let mut times = vec![0i64; n];
            get_ints(env, ids_and_tools, 0, count * 2, ids.as_mut_ptr().cast());
            if jni_clear_exception(env) { return; }
            get_floats(env, axes, 0, count * AXES as jint, values.as_mut_ptr().cast());
            if jni_clear_exception(env) { return; }
            get_longs(env, times_ms, 0, count, times.as_mut_ptr());
            if jni_clear_exception(env) { return; }
            (ids, values, times)
        };
        for (([pointer_id, tool], [x_px, y_px, pressure, tilt, orientation]), time_ms) in ids.into_iter().zip(values).zip(times) {
            let sample = crate::platform::android::touch::sample(tool, pressure, tilt, orientation);
            let _ = dispatch(env, this, Event::Touch { action, flags, pointer_id, x_px, y_px, time_ms, sample }, ptr::null_mut());
        }
    })
}

unsafe extern "system" fn native_long_press_timeout(env: *mut JNIEnv, this: jobject, timeout_ms: jint) {
    jni_guard((), || {
        let _ = dispatch(env, this, Event::LongPressTimeoutChanged(timeout_ms), ptr::null_mut());
    })
}

unsafe extern "system" fn native_wake(env: *mut JNIEnv, this: jobject) {
    jni_guard((), || {
        let mut pending_ui: Option<(Arc<Mutex<Option<ViewBridge>>>, f32, Presentation)> = None;
        HOST.with(|slot| {
            if let Some(host) = slot.borrow_mut().as_mut() {
                let _ = host.stack.pump();
                #[cfg(feature = "accessibility")]
                let _ = host.stack.a11y_receive(&mut host.a11y);
                if !host.state.resumed { let _ = host.stack.take_haptics(); }
                let now = host.now_secs();
                let (apply, _) = step_selection(host, selection::Event::Tick { now });
                if let Some(p) = apply {
                    pending_ui = Some((Arc::clone(&host.bridge), host.current_scale(), p));
                }
            }
        });
        if let Some((bridge, scale, p)) = pending_ui {
            // SAFETY: `env` is the UI thread's `JNIEnv*` and `HOST` is not borrowed.
            unsafe { selection_jni::apply_presentation_bridge(env, &bridge, scale, p) };
        }
        let _ = dispatch(env, this, Event::Wake, ptr::null_mut());
    })
}

unsafe extern "system" fn native_destroy(env: *mut JNIEnv, this: jobject) {
    jni_guard((), || {
        let _ = dispatch(env, this, Event::Destroy, ptr::null_mut());
    })
}
