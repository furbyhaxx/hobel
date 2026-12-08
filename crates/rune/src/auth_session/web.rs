use wasm_bindgen::prelude::*;

use super::{AuthSessionRequest, AuthSessionResult};

#[wasm_bindgen(module = "/src/auth_session/web.js")]
extern "C" {
    #[wasm_bindgen(js_name = openAuthPopup)]
    fn open_auth_popup(url: &str, accepts: &JsValue, reply: &JsValue);
}

pub(super) fn open(request: AuthSessionRequest, reply: impl FnOnce(AuthSessionResult) + 'static) {
    let check = request.clone();
    let accepts =
        Closure::wrap(Box::new(move |url: String| check.matches_callback(&url))
            as Box<dyn Fn(String) -> bool>);
    let js_accepts = accepts.as_ref().clone();
    let finish = Closure::once_into_js(move |status: u8, url: Option<String>| {
        drop(accepts);
        reply(match (status, url) {
            (0, Some(url)) => AuthSessionResult::CallbackUrl(url),
            (1, _) => AuthSessionResult::Cancelled,
            (2, _) => AuthSessionResult::Unsupported,
            (_, error) => AuthSessionResult::Failed(
                error.unwrap_or_else(|| "browser auth session failed".into()),
            ),
        });
    });
    open_auth_popup(request.url(), &js_accepts, &finish);
}
