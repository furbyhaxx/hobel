//! `wasm32` browser bridge: fetches `/api/bundle` on launch, receives live SSE reloads via
//! `hobel_preview_reload(json)`, and posts `preview.submit` / `preview.draft` to the dev server.

#![cfg(target_arch = "wasm32")]

use std::cell::RefCell;

use hobel::AppHandle;
use hobel_script::{Completer, Data};
use std::collections::BTreeMap;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};

use crate::app::{PreviewApp, PreviewState};

thread_local! {
    static HANDLE: RefCell<Option<AppHandle<PreviewState>>> = const { RefCell::new(None) };
    static CATALOG: RefCell<String> = const { RefCell::new(String::new()) };
}

pub(crate) fn run_wasm(app: PreviewApp) {
    let catalog = app.catalog_json();
    CATALOG.with(|c| *c.borrow_mut() = catalog);

    let hobel_app = app.into_app();
    let handle = hobel_app.handle();
    HANDLE.with(|slot| *slot.borrow_mut() = Some(handle.clone()));
    let fetched = std::cell::Cell::new(false);
    let handle_ready = handle.clone();
    hobel_app
        .on_ready(move |_win| {
            if !fetched.replace(true) {
                fetch_initial_bundle(handle_ready.clone());
            }
        })
        .run();
}

fn fetch_initial_bundle(handle: AppHandle<PreviewState>) {
    spawn_local(async move {
        match fetch_text("/api/bundle").await {
            Ok(body) => {
                handle.update(move |s, tx| {
                    let _ = s.apply_bundle_json(&body, Some(tx));
                });
            }
            Err(err) => {
                handle.update(move |s, _tx| {
                    s.last_error = Some(format!("failed to load /api/bundle: {err}"));
                });
            }
        }
    });
}

/// Pushes a refreshed bundle JSON string from browser SSE (`EventSource("/api/events")`) into
/// the running WASM player without restarting the GPU renderer or losing `WidgetStore` state.
#[wasm_bindgen]
pub fn hobel_preview_reload(bundle_json: &str) -> bool {
    let owned = bundle_json.to_owned();
    HANDLE.with(|slot| {
        if let Some(handle) = slot.borrow().as_ref() {
            handle.update(move |s, tx| {
                let _ = s.apply_bundle_json(&owned, Some(tx));
            });
            true
        } else {
            false
        }
    })
}

/// Returns the player's JSON widget & theme catalog to the browser console or Playwright proofs.
#[wasm_bindgen]
pub fn hobel_preview_catalog() -> String {
    CATALOG.with(|c| c.borrow().clone())
}

pub(crate) fn submit_answer(payload: serde_json::Value, done: Completer) {
    spawn_local(async move {
        match post_json("/api/answers", &payload).await {
            Ok(body) => {
                let seq = serde_json::from_str::<serde_json::Value>(&body)
                    .ok()
                    .and_then(|v| v.get("seq").and_then(serde_json::Value::as_i64))
                    .unwrap_or(1);
                let mut obj = BTreeMap::new();
                obj.insert("ok".to_owned(), Data::Bool(true));
                obj.insert("seq".to_owned(), Data::Integer(seq));
                done.complete(Data::Map(obj));
            }
            Err(err) => done.reject(err),
        }
    });
}

pub(crate) fn post_draft(payload: serde_json::Value, done: Completer) {
    spawn_local(async move {
        match post_json("/api/draft", &payload).await {
            Ok(_) => {
                let mut obj = BTreeMap::new();
                obj.insert("ok".to_owned(), Data::Bool(true));
                done.complete(Data::Map(obj));
            }
            Err(err) => done.reject(err),
        }
    });
}

async fn fetch_text(url: &str) -> Result<String, String> {
    let window = web_sys::window().ok_or_else(|| "no window".to_owned())?;
    let init = web_sys::RequestInit::new();
    init.set_method("GET");
    let promise = window.fetch_with_str_and_init(url, &init);
    let resp: web_sys::Response = JsFuture::from(promise)
        .await
        .map_err(|e| format!("{e:?}"))?
        .dyn_into()
        .map_err(|_| "unexpected response".to_owned())?;
    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let text_p = resp.text().map_err(|e| format!("{e:?}"))?;
    JsFuture::from(text_p)
        .await
        .map_err(|e| format!("{e:?}"))?
        .as_string()
        .ok_or_else(|| "non-string body".to_owned())
}

async fn post_json(url: &str, body: &serde_json::Value) -> Result<String, String> {
    let window = web_sys::window().ok_or_else(|| "no window".to_owned())?;
    let headers = web_sys::Headers::new().map_err(|e| format!("{e:?}"))?;
    headers
        .set("Content-Type", "application/json")
        .map_err(|e| format!("{e:?}"))?;
    let serialized = serde_json::to_string(body).map_err(|e| e.to_string())?;
    let init = web_sys::RequestInit::new();
    init.set_method("POST");
    init.set_headers(&headers);
    init.set_body(&JsValue::from_str(&serialized));
    let promise = window.fetch_with_str_and_init(url, &init);
    let resp: web_sys::Response = JsFuture::from(promise)
        .await
        .map_err(|e| format!("{e:?}"))?
        .dyn_into()
        .map_err(|_| "unexpected response".to_owned())?;
    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let text_p = resp.text().map_err(|e| format!("{e:?}"))?;
    JsFuture::from(text_p)
        .await
        .map_err(|e| format!("{e:?}"))?
        .as_string()
        .ok_or_else(|| "non-string body".to_owned())
}
