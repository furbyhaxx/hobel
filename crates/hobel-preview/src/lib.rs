//! Reusable GPU preview player and host-owned stateful widget catalog for `hobel-script`.
//!
//! Ships every built-in design system (`hobel-kit`, `hobel-theme-opencode`, `hobel-fluent`,
//! `hobel-islands`, plus Markdown, Mermaid, and Charts) and lets any Hobel app extend it with
//! custom Rust widgets (`PreviewApp::with_widget`) and custom themes (`PreviewApp::with_theme`).

#![forbid(unsafe_code)]

mod app;
mod catalog;
mod js_api;
mod store;
mod theme;
#[cfg(target_arch = "wasm32")]
mod web_bridge;
mod widgets;

#[cfg(test)]
mod tests;

pub use app::BundleConfig;
pub use app::BundlePayload;
pub use app::PreviewApp;
pub use app::PreviewConfig;
pub use app::PreviewState;
pub use app::SubmitSink;
pub use app::ViewportMode;
pub use app::default_placeholder_sources;
pub use catalog::PreviewCatalog;
pub use catalog::PropMeta;
pub use catalog::ThemeMeta;
pub use catalog::WidgetMeta;
pub use catalog::build_catalog;
pub use catalog::builtin_themes;
pub use catalog::builtin_widgets;
pub use catalog::catalog_json;
pub use hobel_script::Data;
pub use hobel_script::HostNode;
pub use hobel_script::NodeArgs;
pub use hobel_script::Sources;
pub use store::HasWidgetStore;
pub use store::StoreHandle;
pub use store::WidgetStore;
pub use theme::CustomTheme;
pub use theme::PreviewTheme;
pub use theme::ResolvedTheme;
#[cfg(target_arch = "wasm32")]
pub use web_bridge::hobel_preview_catalog;
#[cfg(target_arch = "wasm32")]
pub use web_bridge::hobel_preview_reload;
pub use widgets::CustomWidget;
pub use widgets::PreviewRegistry;
pub use widgets::WidgetContext;
pub use widgets::register_all_widgets;

/// Default browser WASM entrypoint for the generic `hobel-preview` player.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    PreviewApp::new().run();
}
