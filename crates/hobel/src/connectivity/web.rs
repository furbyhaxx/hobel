use std::cell::OnceCell;

use js_sys::Reflect;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

use super::{NetworkStatus, browser_status, publish};

thread_local! {
    static LISTENER: OnceCell<Closure<dyn FnMut()>> = const { OnceCell::new() };
}

pub(super) fn start() {
    let Some(window) = web_sys::window() else { return; };
    let listener = LISTENER.with(|slot| {
        if slot.get().is_some() { return false; }
        let update = Closure::new(|| {
            if let Some(window) = web_sys::window() { publish(read(&window)); }
        });
        let callback = update.as_ref().unchecked_ref();
        let _ = window.add_event_listener_with_callback("online", callback);
        let _ = window.add_event_listener_with_callback("offline", callback);
        if let Ok(connection) = get(window.as_ref(), "navigator").and_then(|nav| get(&nav, "connection"))
            && let Some(target) = connection.dyn_ref::<web_sys::EventTarget>()
        {
            let _ = target.add_event_listener_with_callback("change", callback);
        }
        let _ = slot.set(update);
        true
    });
    if listener { publish(read(&window)); }
}

fn get(object: &JsValue, key: &str) -> Result<JsValue, JsValue> {
    Reflect::get(object, &JsValue::from_str(key))
}

fn read(window: &web_sys::Window) -> NetworkStatus {
    let Ok(nav) = get(window.as_ref(), "navigator") else { return NetworkStatus::unknown(); };
    let online = get(&nav, "onLine").ok().and_then(|v| v.as_bool()).unwrap_or(true);
    let connection = get(&nav, "connection").unwrap_or(JsValue::UNDEFINED);
    let transport = get(&connection, "type").ok().and_then(|v| v.as_string());
    let effective = get(&connection, "effectiveType").ok().and_then(|v| v.as_string());
    let save_data = get(&connection, "saveData").ok().and_then(|v| v.as_bool()).unwrap_or(false);
    browser_status(online, transport.as_deref(), effective.as_deref(), save_data)
}
