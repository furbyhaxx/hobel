//! Synchronizes `Runtime::web_frames` to the browser's `[data-hobel-web-frames]` `<iframe>` layer
//! on every drawn frame without triggering JS work when nothing changed.

use wasm_bindgen::{JsValue, prelude::*};

#[wasm_bindgen(module = "/src/platform/web/bridge.js")]
extern "C" {
    #[wasm_bindgen(js_name = syncWebFrames)]
    fn sync_web_frames_js(handle: &JsValue, json: &str);
}

#[derive(Default)]
pub(super) struct WebFramesSync {
    last: Vec<crate::WebFrameDraw>,
}

impl WebFramesSync {
    pub(super) fn sync(&mut self, handle: &JsValue, draws: &[crate::WebFrameDraw]) {
        if self.last == draws {
            return;
        }
        self.last.clear();
        self.last.extend_from_slice(draws);
        sync_web_frames_js(handle, &crate::el::web_frame::to_json(draws));
    }
}
