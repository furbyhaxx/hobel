//! A web page inside a Hobel app: a sandboxed `El::web_frame` in a scroll view, next to an app
//! text field, a popover that opens over the page, and a switch that unmounts it.
//!
//! On the web the page (`frame.html`, served next to `index.html`) follows its card while the
//! view scrolls and resizes, hides while the popover lies over it, and goes when it unmounts.
//! On native targets `web_frame_supported()` is false and the card shows its placeholder.
//!
//! Usage: `bash scripts/web-build.sh web-frame --out target/web-frame` then copy
//! `examples/web-frame/web/frame.html` into `target/web-frame/` and serve that folder.
//! Natively: `cargo run -p web-frame`.

use hobel::{
    AppSpec, Cx, El, ScrollSpec, TextEdit, WebFrame, col, el, row, text, web_frame_supported,
};
use hobel_kit::{Button, ButtonVariant, Kit, Placement, Popover, TextField, root};

/// The page the frame shows, relative to the app's `index.html`.
const PAGE: &str = "frame.html";
/// Height of the page's card in points.
const FRAME_H: f32 = 420.0;
/// Width at which the controls share one row.
const WIDE: f32 = 640.0;

#[derive(Default)]
pub struct State {
    note: TextEdit,
    menu_open: bool,
    frame_hidden: bool,
}

fn filler(k: &Kit, key: &str, lines: &[&str]) -> El {
    col()
        .key(key)
        .w_full()
        .gap(6.0)
        .padding(16.0)
        .radius(k.radius.md)
        .fill(k.c.surface_weak)
        .children(
            lines
                .iter()
                .map(|l| text(*l).wrap().font(k.ty.ui).color(k.c.text_weak)),
        )
}

fn placeholder(k: &Kit) -> El {
    let words = if web_frame_supported() {
        "The sample page shows here; it hides while an overlay covers it."
    } else {
        "Web pages show in the browser build of this example."
    };
    col()
        .w_full()
        .h_full()
        .center()
        .padding(24.0)
        .child(text(words).wrap().font(k.ty.ui).color(k.c.text_weak))
}

fn page_card(k: &Kit) -> El {
    el().key("page")
        .w_full()
        .h(FRAME_H)
        .radius(k.radius.lg)
        .clip_rounded(k.radius.lg)
        .border(1.0, k.c.border_base)
        .fill(k.c.surface_raised)
        .web_frame(WebFrame::new(PAGE).title("Sample page"))
        .child(placeholder(k))
}

fn controls(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> El {
    let field = TextField::new("App field", &s.note)
        .placeholder("Typed into the app")
        .on_edit(|s: &mut State| &mut s.note)
        .build(k)
        .key("app-field");
    let menu_trigger = Button::new("Menu")
        .variant(ButtonVariant::Outline)
        .on_press(|s: &mut State| s.menu_open = !s.menu_open)
        .build(k);
    let menu = Popover::new("menu")
        .trigger(menu_trigger)
        .title("Popover over the page")
        .child(
            text("While this is open the page hides and its card shows.")
                .wrap()
                .font(k.ty.ui)
                .color(k.c.text_weak),
        )
        .child(el().h(120.0))
        .placement(Placement::BottomEnd)
        .open(s.menu_open)
        .on_close(|s: &mut State| s.menu_open = false)
        .build(k, layer);
    let toggle = Button::new(if s.frame_hidden {
        "Show page"
    } else {
        "Unmount page"
    })
    .on_press(|s: &mut State| s.frame_hidden = !s.frame_hidden)
    .build(k)
    .key("toggle");
    let buttons = row().gap(8.0).child(menu).child(toggle);
    if wide {
        row()
            .w_full()
            .gap(12.0)
            .items_end()
            .child(field.grow(1.0))
            .child(buttons)
    } else {
        col()
            .w_full()
            .gap(12.0)
            .child(field.w_full())
            .child(buttons)
    }
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    let wide = cx.window_size().0 >= WIDE;
    let mut layer = Vec::new();
    let head = col()
        .key("head")
        .w_full()
        .gap(12.0)
        .padding(16.0)
        .fill(k.c.bg_base)
        .child(
            text("Web frame")
                .font(k.ty.ui_medium)
                .color(k.c.text_strong),
        )
        .child(controls(s, &k, &mut layer, wide));
    let mut feed = col()
        .key("feed")
        .w_full()
        .gap(16.0)
        .padding(16.0)
        .child(filler(
            &k,
            "intro",
            &[
                "The card below shows a web page in a sandboxed iframe.",
                "Scroll this view: the page moves with its card and is cut at the view's edges.",
            ],
        ));
    feed = if s.frame_hidden {
        feed
    } else {
        feed.child(page_card(&k))
    };
    let feed = feed
        .child(filler(
            &k,
            "outro",
            &[
                "Below the page.",
                "Click into the page's field and type: the keys go to the page.",
                "Click the app field and type: the keys go to the app.",
            ],
        ))
        .child(el().h(600.0));
    let body = col().w_full().h_full().fill(k.c.bg_base).child(head).child(
        col()
            .key("scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(feed),
    );
    root(body, layer)
}

pub fn spec() -> AppSpec<State> {
    AppSpec::new("Web frame", (1000.0, 760.0), State::default, view)
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    #[cfg(target_arch = "wasm32")]
    {
        if let Err(error) = hobel::App::new(spec()).try_run() {
            log_error(&error.to_string());
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    hobel::run(spec());
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn log_error(message: &str);
}
