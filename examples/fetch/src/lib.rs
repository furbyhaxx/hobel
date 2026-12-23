#![forbid(unsafe_code)]

//! One JSON request on every platform: `ehttp` runs it off the UI thread natively and through the
//! browser's `fetch` on the web, and `AppHandle::update_if` lands the answer. Draws nothing when idle.

use hobel::tok::{self, type_};
use hobel::{App, AppHandle, AppSpec, Cx, El, ScrollSpec, TextEdit, col, el, row, text, text_input};

enum Status { Idle, Loading, Ready(String), Error(String) }

struct State {
    target: TextEdit,
    status: Status,
    handle: AppHandle<State>,
    /// The newest request; an older answer that arrives late is dropped.
    seq: u64,
}

fn format_json(raw: &str) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|e| format!("Invalid JSON: {e}"))?;
    serde_json::to_string_pretty(&value).map_err(|e| format!("Format error: {e}"))
}

fn body_of(answer: ehttp::Result<ehttp::Response>) -> Result<String, String> {
    let response = answer.map_err(|e| format!("Request failed: {e}"))?;
    if !response.ok {
        return Err(format!("HTTP {} {}", response.status, response.status_text));
    }
    format_json(response.text().ok_or("The answer is not text")?)
}

fn fetch_target(state: &mut State, initial: bool) {
    let url = state.target.text.trim().to_owned();
    if url.is_empty() { return; }
    state.seq = state.seq.wrapping_add(1);
    state.status = Status::Loading;
    let (id, handle) = (state.seq, state.handle.clone());
    let mut request = ehttp::Request::get(url);
    request.headers.insert("Accept", "application/json");
    ehttp::fetch(request, move |answer| {
        let body = body_of(answer);
        handle.update_if(move |s, tx| {
            if s.seq != id { return false; }
            s.status = match body { Ok(body) => Status::Ready(body), Err(err) => Status::Error(err) };
            if initial { tx.instant(); }
            true
        });
    });
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let t = tok::theme(cx.system_dark());
    let [top, right, bottom, left] = cx.safe_area();
    let field = text_input(&state.target, type_::BODY).key("target").label("JSON URL")
        .placeholder("JSON URL", t.text_secondary).color(t.text)
        .grow(1.0).h(44.0).padding(12.0).radius(10.0).fill(t.card)
        .on_edit(|s: &mut State| &mut s.target)
        .on_submit(|s: &mut State, _| fetch_target(s, false));
    let button = el().key("fetch").h(44.0).px(16.0).center().radius(10.0).fill(t.control_off)
        .child(text("Fetch").font(type_::LABEL).color(t.text))
        .on_press(|s: &mut State| fetch_target(s, false));
    let (label, body) = match &state.status {
        Status::Idle => ("Idle", String::new()),
        Status::Loading => ("Loading…", String::new()),
        Status::Ready(json) => ("Response", json.clone()),
        Status::Error(err) => ("Error", err.clone()),
    };
    col().w_full().h_full().pt(16.0 + top).pr(16.0 + right).pb(16.0 + bottom).pl(16.0 + left).gap(12.0).fill(t.bg)
        .child(text("Fetch JSON").font(type_::TITLE).color(t.text))
        .child(row().w_full().gap(8.0).child(field).child(button))
        .child(text(label).font(type_::LABEL).color(t.text_secondary))
        .child(col().key("output").w_full().grow(1.0).shrink().padding(12.0).radius(10.0).fill(t.card)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(text(body).font(type_::BODY.mono()).color(t.text).w_full()))
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    let app = App::new(AppSpec::new("Fetch", (480.0, 560.0), || unreachable!(), view));
    let handle = app.handle();
    let own = handle.clone();
    app.init(move || State {
        target: TextEdit::new("https://httpbin.org/json"),
        status: Status::Idle,
        handle: own,
        seq: 0,
    })
    .on_ready(move |_| handle.update(|s, tx| { tx.instant(); fetch_target(s, true); }))
    .run();
}
