use js_sys::{Function, Object, Promise, Reflect};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;

use super::{LocationAccuracy, LocationFix, LocationResult};

fn field(value: &JsValue, key: &str) -> Option<JsValue> {
    Reflect::get(value, &key.into()).ok()
}

pub(super) fn request(
    accuracy: LocationAccuracy,
    timeout_ms: u32,
    reply: impl FnOnce(LocationResult) + 'static,
) {
    let Some((geo, get_position)) = field(&js_sys::global(), "navigator")
        .and_then(|nav| field(&nav, "geolocation"))
        .and_then(|geo| {
            Some((
                geo.clone(),
                field(&geo, "getCurrentPosition")?
                    .dyn_into::<Function>()
                    .ok()?,
            ))
        })
    else {
        reply(LocationResult::Unsupported);
        return;
    };
    let opts = Object::new();
    let _ = Reflect::set(
        &opts,
        &"enableHighAccuracy".into(),
        &(accuracy == LocationAccuracy::Fine).into(),
    );
    let _ = Reflect::set(&opts, &"timeout".into(), &timeout_ms.into());
    let mut callbacks = None;
    let promise = Promise::new(&mut |resolve, reject| {
        let success = Closure::wrap(Box::new(move |position: JsValue| {
            let _ = resolve.call1(&JsValue::UNDEFINED, &position);
        }) as Box<dyn FnMut(JsValue)>);
        let error = Closure::wrap(Box::new({
            let reject = reject.clone();
            move |error: JsValue| {
                let _ = reject.call1(&JsValue::UNDEFINED, &error);
            }
        }) as Box<dyn FnMut(JsValue)>);
        match get_position.call3(&geo, success.as_ref(), error.as_ref(), &opts) {
            Ok(_) => callbacks = Some((success, error)),
            Err(err) => {
                let _ = reject.call1(&JsValue::UNDEFINED, &err);
            }
        }
    });
    wasm_bindgen_futures::spawn_local(async move {
        let result = JsFuture::from(promise).await;
        drop(callbacks);
        reply(match result {
            Ok(position) => read_fix(position),
            Err(error) => classify_error(error),
        });
    });
}

fn read_fix(position: JsValue) -> LocationResult {
    let coords = field(&position, "coords").unwrap_or(JsValue::UNDEFINED);
    let number = |key| field(&coords, key).and_then(|v| v.as_f64());
    let timestamp = field(&position, "timestamp")
        .and_then(|v| v.as_f64())
        .filter(|n| *n >= 0.0 && *n < u64::MAX as f64)
        .map(|n| n as u64);
    LocationFix::from_platform(
        number("latitude").unwrap_or(f64::NAN),
        number("longitude").unwrap_or(f64::NAN),
        number("accuracy").map(|m| m as f32),
        number("altitude"),
        timestamp,
    )
}

fn classify_error(error: JsValue) -> LocationResult {
    match field(&error, "code").and_then(|v| v.as_f64()) {
        Some(1.0) => LocationResult::Denied,
        Some(2.0) => LocationResult::Unavailable,
        Some(3.0) => LocationResult::Failed("location request timed out".into()),
        _ if matches!(
            field(&error, "name").and_then(|v| v.as_string()).as_deref(),
            Some("SecurityError" | "NotAllowedError")
        ) =>
        {
            LocationResult::Denied
        }
        _ => LocationResult::Failed(
            field(&error, "message")
                .and_then(|v| v.as_string())
                .or_else(|| error.as_string())
                .unwrap_or_else(|| "browser location request failed".into()),
        ),
    }
}
