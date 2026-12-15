//! JNI bridge between `dev.hobel.HobelView` (Android UI thread), a shared [`AndroidSurface`],
//! and Hobel's in-activity [`PageStack`].
//!
//! `hobel::android_main!` exports `JNI_OnLoad`, which stores `JavaVM*`, binds all `HobelView`
//! native methods via `RegisterNatives`, installs logcat forwarding, and records the app entry
//! function. When `HobelView` initializes on the UI thread, `nativeInit` invokes the app entry
//! function; `App::try_run` and `run_windows` hand their window specs into the thread-local
//! Android host slot and return immediately so Android's `Looper` and `Choreographer` drive every
//! frame.
//!
//! The native methods and their `RegisterNatives` table live in [`jni`], text-selection routing in
//! [`selection`], and the `Effect` interpreter that runs a machine step in [`emit`].

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ptr;
use std::sync::{Arc, Mutex, OnceLock};

use jni_sys::{JNIEnv, jmethodID, jobject};

use crate::app::App;
use crate::runtime::Waker;
use crate::windows::{AnyWindowSpec, Display, WindowSpec};

use super::bridge::{self, jni_delete_global_ref};
use super::machine::{State, Surface};
use super::stack::PageStack;
use super::surface::AndroidSurface;
use super::system_api;

use self::emit::post_wake_from_any_thread;

mod app_context;
mod autofill;
mod emit;
mod jni;
mod message_dialog;
mod preferences_jni;
mod selection;
mod spell;

pub use self::jni::jni_on_load;
#[cfg(feature = "accessibility")]
pub(super) use self::emit::schedule_a11y_wake;
pub(crate) use self::message_dialog::post as post_message_dialog;
pub(super) use self::jni::{
    deliver_file_pick_from_jni, deliver_ime_edit, deliver_key_up, deliver_text_input,
    query_ime_window,
};
pub(super) use self::selection::{
    handle_selection_caret_tap, handle_selection_grab, handle_selection_move,
    handle_selection_release, handle_selection_toolbar_action,
};

static APP_ENTRY: OnceLock<fn()> = OnceLock::new();
static CURRENT_BRIDGE: Mutex<std::sync::Weak<Mutex<Option<ViewBridge>>>> =
    Mutex::new(std::sync::Weak::new());

pub(super) fn start_for_background() {
    if !crate::background::has_android_handler()
        && let Some(entry) = APP_ENTRY.get()
    {
        struct ClearSpecs;
        impl Drop for ClearSpecs {
            fn drop(&mut self) { PENDING_SPECS.with(|slot| slot.borrow_mut().take()); }
        }
        if HOST.with(|slot| slot.borrow().is_none()) {
            let _clear = ClearSpecs;
            entry();
        }
    }
}

/// JNI global reference to the live `dev.hobel.HobelView` instance and its cached Java callbacks.
pub(super) struct ViewBridge {
    pub(super) obj: jobject,
    schedule_frame: jmethodID,
    cancel_frame: jmethodID,
    schedule_wake_after: jmethodID,
    post_wake: jmethodID,
    #[cfg(any(debug_assertions, feature = "tooling"))]
    post_inspect_wake: jmethodID,
    perform_haptic: jmethodID,
    set_ime_state: jmethodID,
    update_ime_selection: jmethodID,
    autofill: autofill::Methods,
    schedule_a11y_wake_after: jmethodID,
    cancel_a11y_wake: jmethodID,
    pub(super) api_level: i32,
    pub(super) start_document_pick: jmethodID,
    pub(super) open_document_fd: jmethodID,
    pub(super) list_document_tree: jmethodID,
    pub(super) update_selection_ui: jmethodID,
    check_spelling: jmethodID,
    add_to_dictionary: jmethodID,
    pub(super) set_surface_translucent: jmethodID,
    post_message_dialog: jmethodID,
    pub(super) system_api: system_api::Methods,
}

// SAFETY: JNI global references and `jmethodID`s are process-wide and safe to pass across threads
// when accessed through a thread-attached `JNIEnv*`.
unsafe impl Send for ViewBridge {}
// SAFETY: all mutations/destruction are synchronized by the owning `Mutex`.
unsafe impl Sync for ViewBridge {}

pub(super) struct Host {
    state: State,
    selection: super::selection::State,
    autofill: super::autofill::State,
    started_at: crate::time::Instant,
    pub(super) stack: PageStack,
    surface: Option<AndroidSurface>,
    pending_frame_time_nanos: i64,
    surface_translucent: bool,
    display_wide_color: bool,
    keep_awake: bool,
    native_window: *mut ndk_sys::ANativeWindow,
    bridge: Arc<Mutex<Option<ViewBridge>>>,
    waker: Waker,
    #[cfg(feature = "accessibility")]
    pub(super) a11y: crate::a11y::android::Adapter,
}

impl Host {
    fn new(bridge: ViewBridge) -> Self {
        let bridge = Arc::new(Mutex::new(Some(bridge)));
        *CURRENT_BRIDGE.lock().unwrap_or_else(|e| e.into_inner()) = Arc::downgrade(&bridge);
        message_dialog::register_view(Arc::downgrade(&bridge));
        system_api::register_view(Arc::downgrade(&bridge));
        let wake_bridge = Arc::clone(&bridge);
        let waker: Waker = Arc::new(move || post_wake_from_any_thread(&wake_bridge));
        let links = crate::open_url::incoming::android_inbox();
        links.begin_android_launch();
        crate::share::incoming::INBOX.begin_launch();
        let mut stack = PageStack::new(waker.clone(), links);
        let (dark, preferences) = super::preferences::current();
        let mut state = State::default();
        state.dark = dark;
        state.preferences = preferences;
        stack.set_dark(dark);
        stack.set_preferences(preferences);
        stack.set_presentation(state.presentation());
        #[cfg(feature = "accessibility")]
        let a11y = crate::a11y::android::Adapter::new(waker.clone());
        Self {
            state,
            selection: super::selection::State::default(),
            autofill: super::autofill::State::default(),
            started_at: crate::time::now(),
            stack,
            surface: None,
            pending_frame_time_nanos: 0,
            surface_translucent: false,
            display_wide_color: false,
            keep_awake: false,
            native_window: ptr::null_mut(),
            bridge,
            waker,
            #[cfg(feature = "accessibility")]
            a11y,
        }
    }

    fn now_secs(&self) -> f64 {
        self.started_at.elapsed().as_secs_f64()
    }

    fn current_scale(&self) -> f32 {
        match self.state.surface {
            Surface::Attached { scale, .. } if scale.is_finite() && scale > 0.0 => scale,
            _ => 1.0,
        }
    }

    /// Returns a pending `HobelView.setSurfaceTranslucent(boolean)` call when the top page's
    /// transparency differs from what was last pushed to `HobelView`. Call the returned JNI method
    /// only after releasing the `HOST` borrow, because `SurfaceHolder.setFormat` can invoke
    /// surface callbacks synchronously on the UI thread.
    pub(super) fn take_surface_translucent_sync(
        &mut self,
        env: *mut JNIEnv,
    ) -> Option<(bridge::LocalRef, jmethodID, bool)> {
        let want = self.stack.top_transparent();
        if want == self.surface_translucent {
            return None;
        }
        self.surface_translucent = want;
        let guard = self.bridge.lock().unwrap_or_else(|e| e.into_inner());
        let view = guard.as_ref()?;
        if view.set_surface_translucent.is_null() {
            return None;
        }
        // SAFETY: `env` is the UI thread's `JNIEnv*` and `view.obj` is live under the lock.
        unsafe { bridge::LocalRef::promote(env, view.obj) }
            .map(|obj| (obj, view.set_surface_translucent, want))
    }

    fn release_native_window(&mut self) {
        if !self.native_window.is_null() {
            let win = self.native_window;
            self.native_window = ptr::null_mut();
            // SAFETY: `win` was acquired from `ANativeWindow_fromSurface` and any `wgpu::Surface`
            // referencing it has already been dropped via `surface.detach_surface()`.
            unsafe { ndk_sys::ANativeWindow_release(win) };
        }
    }

    fn take_bridge_for_shutdown(&mut self, env: *mut JNIEnv) -> Option<ViewBridge> {
        if let Some(surface) = &mut self.surface {
            surface.detach_surface();
        }
        let _ = self.stack.take_haptics();
        self.stack.shutdown();
        self.surface = None;
        self.release_native_window();
        // SAFETY: `env` is the UI thread's valid `JNIEnv*`.
        unsafe { bridge::clear_link_target(env) };
        self.bridge.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    fn shutdown(&mut self, env: *mut JNIEnv) {
        if let Some(bridge) = self.take_bridge_for_shutdown(env) {
            // SAFETY: `env` is the UI thread's valid `JNIEnv*` and `bridge.obj` is a live global ref.
            unsafe { jni_delete_global_ref(env, bridge.obj) };
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if let Some(surface) = &mut self.surface { surface.detach_surface(); }
        self.stack.shutdown();
        self.surface = None;
        self.release_native_window();
    }
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
    static PENDING_SPECS: RefCell<Option<Vec<AnyWindowSpec>>> = const { RefCell::new(None) };
}

pub(super) fn view_bridge() -> Option<Arc<Mutex<Option<ViewBridge>>>> {
    HOST.with(|slot| slot.try_borrow().ok()?.as_ref().map(|host| Arc::clone(&host.bridge)))
}

/// Returns the active Android view bridge from any thread (UI thread or background worker).
pub(super) fn view_bridge_global() -> Option<Arc<Mutex<Option<ViewBridge>>>> {
    CURRENT_BRIDGE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .upgrade()
}

#[inline]
pub(super) fn with_host_mut<R>(f: impl FnOnce(&mut Host) -> R) -> Option<R> {
    HOST.with(|slot| slot.borrow_mut().as_mut().map(f))
}

fn install_initial_specs(specs: Vec<AnyWindowSpec>) {
    HOST.with(|slot| {
        if let Some(host) = slot.borrow_mut().as_mut() {
            host.stack.set_initial(specs);
            let _ = host.stack.pump();
        } else {
            PENDING_SPECS.with(|pending| *pending.borrow_mut() = Some(specs));
        }
    });
}

/// Installs an `App<S>` (and any secondary windows added via `App::window`) into the Android
/// UI-thread host slot and returns immediately. Called by `App::try_run` on `target_os = "android"`.
pub(crate) fn run<S: 'static>(app: App<S>) -> Result<(), String> {
    install_initial_specs(vec![WindowSpec::from_app("main", app).into()]);
    Ok(())
}

/// Installs windows built by a `run_windows` factory into the Android UI-thread host slot and
/// returns immediately.
pub(crate) fn run_windows(
    factory: Box<dyn FnOnce(&[Display]) -> Vec<AnyWindowSpec>>,
) -> Result<(), String> {
    let display = Display {
        id: None,
        name: Some("Android".into()),
        position: (0, 0),
        size: (1080, 2400),
        scale: 3.0,
        primary: true,
    };
    let specs = factory(&[display]);
    if specs.is_empty() {
        return Err("the app created no windows".into());
    }
    install_initial_specs(specs);
    Ok(())
}

/// Wakes the Android host when `hobel::open_window` is called outside an active host turn.
/// Inside an active turn (`HOST` already borrowed), the turn's own `stack.pump()` drains `OPENED`.
pub(crate) fn notify_opened() {
    let waker = HOST.with(|slot| {
        slot.try_borrow()
            .ok()
            .and_then(|borrow| borrow.as_ref().map(|host| host.waker.clone()))
    });
    if let Some(waker) = waker {
        waker();
    }
}
