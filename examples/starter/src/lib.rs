#![forbid(unsafe_code)]

mod app;
mod model;
mod store;
#[cfg(test)]
mod tests;
mod theme;
mod ui;

use hobel::{App, AppSpec};

use app::State;

fn spec() -> AppSpec<State> {
    AppSpec {
        min_size: Some((360.0, 480.0)),
        scenes: ui::SCENES,
        poll: Some(State::poll),
        on_key: Some(State::on_key),
        ..AppSpec::new(theme::APP_NAME, (1180.0, 780.0), State::default, ui::view)
    }
}

/// Draws the app icon from `theme.rs`. Run `hobel screenshot --example icon -o assets/icon.png`.
pub fn icon() {
    hobel::run(AppSpec::new("Icon", (512.0, 512.0), || (), |_, _| theme::BRAND.app_icon(theme::APP_MARK, 512.0)));
}

/// Runs the app on every platform.
pub fn start() {
    let app = App::new(spec()).app_id(theme::APP_ID);
    let handle = app.handle();
    app.on_ready(move |_| store::load(handle.clone())).run();
}

hobel::android_main!(start);

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn web_start() {
    start();
}
