//! The `hobel preview` player (`player` feature): one surface in preview chrome, the desktop
//! binary, and the browser entry with its dev-server bridge.

mod app;
mod host;
mod web_bridge;

pub use app::PreviewApp;
pub use app::PreviewConfig;
pub use app::PreviewState;
pub use app::ViewportMode;
pub use host::SubmitSink;
#[cfg(target_arch = "wasm32")]
pub use web_bridge::hobel_preview_catalog;
#[cfg(target_arch = "wasm32")]
pub use web_bridge::hobel_preview_reload;
