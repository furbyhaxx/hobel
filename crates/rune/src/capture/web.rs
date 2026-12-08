use js_sys::Promise;
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen_futures::JsFuture;

use super::{CameraFacing, CaptureOptions, CaptureResult};
use crate::FileHandle;

#[wasm_bindgen(module = "/src/platform/web/bridge.js")]
extern "C" {
    #[wasm_bindgen(catch, js_name = capturePhoto)]
    fn capture_photo(facing: &str) -> Result<Promise, JsValue>;
}

pub(super) fn capture(options: CaptureOptions, reply: impl FnOnce(CaptureResult) + 'static) {
    let facing = match options.camera_facing() {
        CameraFacing::Back => "environment",
        CameraFacing::Front => "user",
    };
    let promise = match capture_photo(facing) {
        Ok(promise) => promise,
        Err(err) => return reply(classify_error(err)),
    };
    wasm_bindgen_futures::spawn_local(async move {
        reply(match JsFuture::from(promise).await {
            Ok(value) if value.is_null() => CaptureResult::Cancelled,
            Ok(value) if value.is_undefined() => CaptureResult::Unsupported,
            Ok(value) => captured_file(value),
            Err(err) => classify_error(err),
        });
    });
}

fn captured_file(value: JsValue) -> CaptureResult {
    let field = |name: &str| js_sys::Reflect::get(&value, &name.into()).ok();
    let Some(id) = field("id").and_then(|id| id.as_f64()).map(|id| id as u32) else {
        return CaptureResult::Failed("browser returned no photo".into());
    };
    let name = field("name")
        .and_then(|v| v.as_string())
        .unwrap_or_default();
    let mime = field("type").and_then(|v| v.as_string());
    let size = field("size")
        .and_then(|v| v.as_f64())
        .map(|size| size as u64);
    CaptureResult::Captured(FileHandle::from_web(id, name, mime, size))
}

fn classify_error(error: JsValue) -> CaptureResult {
    let name = js_sys::Reflect::get(&error, &"name".into())
        .ok()
        .and_then(|v| v.as_string());
    match name.as_deref() {
        Some("AbortError") => CaptureResult::Cancelled,
        Some("NotAllowedError" | "SecurityError") => CaptureResult::Denied,
        _ => {
            let message = js_sys::Reflect::get(&error, &"message".into())
                .ok()
                .and_then(|v| v.as_string())
                .or_else(|| error.as_string());
            CaptureResult::Failed(message.unwrap_or_else(|| "browser camera capture failed".into()))
        }
    }
}
