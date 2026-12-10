use js_sys::{Function, Promise, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};

use super::{ScreenOrientation, SystemBarsMode, screen_orientation, system_bars};

pub(super) fn apply_orientation(orientation: ScreenOrientation) {
    let Some(window) = web_sys::window() else { return; };
    let Some(api) = get(window.as_ref(), "screen").and_then(|screen| get(&screen, "orientation")) else { return; };
    let name = match orientation {
        ScreenOrientation::Auto => { call(&api, "unlock", None); return; }
        ScreenOrientation::Portrait => "portrait",
        ScreenOrientation::Landscape => "landscape",
    };
    if let Some(promise) = promise(&api, "lock", Some(&JsValue::from_str(name))) {
        spawn_local(async move { let _ = JsFuture::from(promise).await; });
    }
}

pub(super) fn apply_bars(mode: SystemBarsMode) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else { return; };
    let Some(root) = document.document_element() else { return; };
    if mode == SystemBarsMode::Normal {
        let fullscreen = get(document.as_ref(), "fullscreenElement");
        if fullscreen.as_ref() == Some(root.as_ref())
            && let Some(promise) = promise(document.as_ref(), "exitFullscreen", None)
        {
            spawn_local(async move { let _ = JsFuture::from(promise).await; });
        }
    } else if let Some(promise) = promise(root.as_ref(), "requestFullscreen", None) {
        spawn_local(async move {
            if JsFuture::from(promise).await.is_ok() {
                if system_bars() == SystemBarsMode::Normal {
                    apply_bars(SystemBarsMode::Normal);
                } else {
                    apply_orientation(screen_orientation());
                }
            }
        });
    }
}

fn get(object: &JsValue, name: &str) -> Option<JsValue> {
    Reflect::get(object, &JsValue::from_str(name)).ok()
}

fn call(object: &JsValue, name: &str, arg: Option<&JsValue>) -> Option<JsValue> {
    let fx = get(object, name)?.dyn_into::<Function>().ok()?;
    match arg {
        Some(arg) => fx.call1(object, arg).ok(),
        None => fx.call0(object).ok(),
    }
}

fn promise(object: &JsValue, name: &str, arg: Option<&JsValue>) -> Option<Promise> {
    call(object, name, arg)?.dyn_into().ok()
}
