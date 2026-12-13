//! One reply per Android framework operation, including unsupported hosts.

use serde_json::Value;

pub(crate) fn send(
    feature: &str,
    request: Value,
    reply: impl FnOnce(Result<Value, String>) + Send + 'static,
) {
    #[cfg(target_os = "android")]
    if !crate::share::headless() {
        return crate::platform::android::bridge::requests::send(feature, request, Box::new(reply));
    }
    let _ = (feature, request);
    reply(Err("Unsupported".into()));
}
