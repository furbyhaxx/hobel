use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;

use super::{ShareRequest, ShareResult};

fn navigator_share_fn() -> Option<(JsValue, js_sys::Function)> {
    let nav = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("navigator")).ok()?;
    if nav.is_null() || nav.is_undefined() {
        return None;
    }
    let share = js_sys::Reflect::get(&nav, &JsValue::from_str("share")).ok()?;
    let func = share.dyn_into::<js_sys::Function>().ok()?;
    Some((nav, func))
}

pub(super) fn is_supported() -> bool {
    navigator_share_fn().is_some()
}

pub(super) fn share(request: ShareRequest, reply: impl FnOnce(ShareResult) + 'static) {
    let Some((nav, func)) = navigator_share_fn() else {
        reply(ShareResult::Unsupported);
        return;
    };
    let data = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&data, &JsValue::from_str("text"), &JsValue::from_str(request.text_content()));
    if let Some(title) = request.title_text().or_else(|| request.subject_text()) {
        let _ = js_sys::Reflect::set(&data, &JsValue::from_str("title"), &JsValue::from_str(title));
    }
    let promise = match func.call1(&nav, &data) {
        Ok(val) => match val.dyn_into::<js_sys::Promise>() {
            Ok(p) => p,
            Err(_) => {
                reply(ShareResult::Shared);
                return;
            }
        },
        Err(err) => {
            reply(classify_js_error(err));
            return;
        }
    };
    wasm_bindgen_futures::spawn_local(async move {
        let outcome = match wasm_bindgen_futures::JsFuture::from(promise).await {
            Ok(_) => ShareResult::Shared,
            Err(err) => classify_js_error(err),
        };
        reply(outcome);
    });
}

fn classify_js_error(err: JsValue) -> ShareResult {
    let name = js_sys::Reflect::get(&err, &JsValue::from_str("name"))
        .ok()
        .and_then(|v| v.as_string());
    if name.as_deref() == Some("AbortError") {
        return ShareResult::Dismissed;
    }
    let message = js_sys::Reflect::get(&err, &JsValue::from_str("message"))
        .ok()
        .and_then(|v| v.as_string())
        .or_else(|| err.as_string())
        .or(name)
        .unwrap_or_else(|| "browser share failed".into());
    ShareResult::Failed(message)
}
