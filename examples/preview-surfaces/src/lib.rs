//! Two live preview surfaces of one bundle beside a host text field: a 390 × 844 phone and a
//! 1440 × 900 desktop, native and in the browser.
//!
//! Each surface runs its own copy of `screen.tsx` (precompiled by `build.rs`): typing in one
//! leaves the other alone, Tab walks through both and back to the host field, and the scripts'
//! `preview.submit` / `preview.notify` calls land in the host's status line.
//!
//! Usage: `cargo run -p preview-surfaces`, or `hobel run -d web -p preview-surfaces` in a
//! browser.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use hobel::{App, AppSpec, Cx, El, TextEdit, Tx, Waker, col, row, text, text_input};
use hobel_preview::{
    BundlePayload, HostReply, PreviewHost, PreviewSurface, SurfaceOptions, Viewport,
};

/// The bundle `build.rs` makes from `screen.tsx`.
const BUNDLE: &str = include_str!(concat!(env!("OUT_DIR"), "/bundle.json"));

/// Where the scripts' `@hobel/preview` calls end up: the host's status line.
struct StatusLine {
    last: Rc<RefCell<String>>,
    sent: RefCell<u64>,
}

impl PreviewHost for StatusLine {
    fn submit(&self, payload: serde_json::Value, reply: HostReply) {
        let seq = {
            let mut sent = self.sent.borrow_mut();
            *sent += 1;
            *sent
        };
        *self.last.borrow_mut() = format!("submitted {payload}");
        reply.ok(Some(seq));
    }

    fn draft(&self, _payload: serde_json::Value, reply: HostReply) {
        reply.ok(None);
    }

    fn notify(&self, message: &str) {
        message.clone_into(&mut self.last.borrow_mut());
    }

    fn state(&self) -> Option<String> {
        None
    }
}

/// The host app: two surfaces, a field of its own, and the scripts' last message.
pub struct Studio {
    phone: PreviewSurface<Studio>,
    desktop: PreviewSurface<Studio>,
    note: TextEdit,
    status: Rc<RefCell<String>>,
}

fn init() -> Studio {
    let status = Rc::new(RefCell::new(String::from(
        "Point at a control to see its JSX source.",
    )));
    let host: Rc<dyn PreviewHost> = Rc::new(StatusLine {
        last: Rc::clone(&status),
        sent: RefCell::new(0),
    });
    let mut bundle = BundlePayload::from_json(BUNDLE).unwrap_or_else(|err| BundlePayload {
        error: Some(err.to_string()),
        ..BundlePayload::default()
    });
    bundle
        .files
        .insert("tokens.json".into(), include_str!("../tokens.json").into());
    let options = SurfaceOptions::new().host(host);
    Studio {
        phone: PreviewSurface::with_options(
            bundle.clone(),
            None,
            Viewport::phone().dark(true),
            options.clone(),
        ),
        desktop: PreviewSurface::with_options(bundle, None, Viewport::desktop(), options),
        note: TextEdit::default(),
        status,
    }
}

fn inspect(surface: &PreviewSurface<Studio>, cx: &Cx<Studio>) -> El {
    let screen = surface.clone();
    surface
        .view(cx)
        .on_pointer_move_local(move |_: &mut Studio, p, tx| {
            screen.pick_in(tx, [p.x, p.y], |s, hit, _| {
                if let Some(hit) = hit
                    && let Some(source) = hit.source
                {
                    *s.status.borrow_mut() = format!(
                        "<{}>  {}  ·  {}:{}:{}",
                        hit.tag,
                        hit.key_path.join("/"),
                        source.file,
                        source.line,
                        source.column,
                    );
                }
            });
        })
}

fn view(s: &Studio, cx: &mut Cx<Studio>) -> El {
    let header = row()
        .key("host-header")
        .w_full()
        .h(48.0)
        .px(16.0)
        .gap(16.0)
        .center_y()
        .child(text("Studio").font(hobel::tok::type_::BODY))
        .child(
            text_input(&s.note, hobel::tok::type_::BODY)
                .key("host-note")
                .label("Host note")
                .w(240.0)
                .on_edit(|s: &mut Studio| &mut s.note),
        )
        .child(
            text(s.status.borrow().clone())
                .key("status")
                .font(hobel::tok::type_::BODY),
        );
    let surfaces = row()
        .key("surfaces")
        .gap(24.0)
        .padding(24.0)
        .child(inspect(&s.phone, cx))
        .child(inspect(&s.desktop, cx));
    col().w_full().h_full().child(header).child(
        col()
            .key("stage")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll_xy()
            .child(surfaces),
    )
}

/// Builds the example app.
pub fn app() -> App<Studio> {
    let mut spec = AppSpec::new("Preview surfaces", (1960.0, 1020.0), init, view);
    spec.setup = Some(|s: &mut Studio, waker: Waker| {
        s.phone.set_waker(waker.clone());
        s.desktop.set_waker(waker);
    });
    spec.poll = Some(|s: &mut Studio, now: f64, tx: &mut Tx| {
        let phone = s.phone.poll(now, tx);
        s.desktop.poll(now, tx) | phone
    });
    App::new(spec)
}

/// Runs the example (the browser entry on `wasm32`).
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    app().run();
}
