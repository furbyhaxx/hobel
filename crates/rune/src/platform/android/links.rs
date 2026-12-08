//! Incoming Android links from `ACTION_VIEW` intents or an embedding host.

use jni_sys::{jboolean, jobject, jstring, JNIEnv};

use crate::open_url::incoming;

use super::bridge::{from_jstring, jni_guard};

/// Forwards an incoming URL to [`App::on_open_url`](crate::App::on_open_url). Valid URLs are kept
/// until the initial pages register; after startup they go to the first page still listening.
/// The hook runs on the Android UI thread, even if a host forwards a URL from another thread.
pub fn handle_open_url(url: &str) {
    dispatch_open_url(url);
}

fn dispatch_open_url(url: &str) -> bool {
    if let Some(url) = incoming::sanitize_incoming_url(url) {
        if super::bridge::auth::receive(&url) {
            return true;
        }
        incoming::receive(url);
    }
    false
}

#[allow(unsafe_code)]
pub(super) unsafe extern "system" fn native_open_url(
    env: *mut JNIEnv,
    _: jobject,
    url: jstring,
) -> jboolean {
    jni_guard(0, || {
        // SAFETY: ART supplies the current thread's JNI environment and a live string reference.
        unsafe { from_jstring(env, url) }
            .is_some_and(|url| dispatch_open_url(&url))
            .into()
    })
}
