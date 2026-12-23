//! `wasm32` browser bridge: fetches `/api/bundle` on launch, receives live SSE reloads via
//! `hobel_preview_reload(json)`, and posts `preview.submit` / `preview.draft` to the dev server.

#![cfg(target_arch = "wasm32")]

use std::cell::RefCell;

use hobel::AppHandle;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};

use super::app::{PreviewApp, PreviewState};
use crate::surface::HostReply;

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
                    s.apply_bundle_json(&body, tx);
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
                s.apply_bundle_json(&owned, tx);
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

pub(crate) fn submit_answer(payload: serde_json::Value, reply: HostReply) {
    spawn_local(async move {
        match post_json("/api/answers", &payload).await {
            Ok(body) => {
                let seq = serde_json::from_str::<serde_json::Value>(&body)
                    .ok()
                    .and_then(|v| v.get("seq").and_then(serde_json::Value::as_u64));
                reply.ok(seq);
            }
            Err(err) => reply.err(err.to_string()),
        }
    });
}

pub(crate) fn post_draft(payload: serde_json::Value, reply: HostReply) {
    spawn_local(async move {
        match post_json("/api/draft", &payload).await {
            Ok(_) => reply.ok(None),
            Err(err) => reply.err(err.to_string()),
        }
    });
}

/// Why a request to the dev server failed.
#[derive(Debug)]
enum FetchError {
    NoWindow,
    Js(String),
    Status(u16),
    NotText,
    Encode(serde_json::Error),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoWindow => f.write_str("no window"),
            Self::Js(e) => f.write_str(e),
            Self::Status(code) => write!(f, "HTTP {code}"),
            Self::NotText => f.write_str("non-string body"),
            Self::Encode(e) => write!(f, "cannot encode the request: {e}"),
        }
    }
}

fn js_err(e: JsValue) -> FetchError {
    FetchError::Js(format!("{e:?}"))
}

async fn fetch_text(url: &str) -> Result<String, FetchError> {
    let init = web_sys::RequestInit::new();
    init.set_method("GET");
    send(url, &init).await
}

async fn post_json(url: &str, body: &serde_json::Value) -> Result<String, FetchError> {
    let headers = web_sys::Headers::new().map_err(js_err)?;
    headers
        .set("Content-Type", "application/json")
        .map_err(js_err)?;
    let serialized = serde_json::to_string(body).map_err(FetchError::Encode)?;
    let init = web_sys::RequestInit::new();
    init.set_method("POST");
    init.set_headers(&headers);
    init.set_body(&JsValue::from_str(&serialized));
    send(url, &init).await
}

async fn send(url: &str, init: &web_sys::RequestInit) -> Result<String, FetchError> {
    let window = web_sys::window().ok_or(FetchError::NoWindow)?;
    let resp: web_sys::Response = JsFuture::from(window.fetch_with_str_and_init(url, init))
        .await
        .map_err(js_err)?
        .dyn_into()
        .map_err(js_err)?;
    if !resp.ok() {
        return Err(FetchError::Status(resp.status()));
    }
    JsFuture::from(resp.text().map_err(js_err)?)
        .await
        .map_err(js_err)?
        .as_string()
        .ok_or(FetchError::NotText)
}
