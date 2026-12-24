//! Live `hobel-script` UI previews with real Hobel widgets.
//!
//! [`PreviewSurface`] is one live preview screen any Hobel app can embed, several at a time,
//! native and `wasm32`: it runs a preview bundle's scripts, keeps typed text and other widget
//! values across reloads, and renders every built-in design system (`hobel-kit`,
//! `hobel-theme-opencode`, `hobel-fluent`, `hobel-islands`, plus Markdown, Mermaid, and Charts)
//! and custom Rust widgets and themes ([`PreviewRegistry`]).
//!
//! The `player` feature adds the `hobel preview` player around one surface ([`PreviewApp`]):
//! the desktop binary and the browser bridge. Library users leave it off.
//!
//! | Feature        | Adds |
//! |----------------|------|
//! | `player`       | [`PreviewApp`], the `hobel-preview` binary, and the `wasm32` dev-server bridge (`hobel_preview_reload`, `hobel_preview_catalog`) |
//! | `player-entry` | `player` plus the built-in player's `wasm32` start entry (custom players define their own) |

#![forbid(unsafe_code)]

mod bundle;
mod catalog;
#[cfg(not(target_arch = "wasm32"))]
mod contrast;
mod js_api;
#[cfg(feature = "player")]
mod player;
#[cfg(not(target_arch = "wasm32"))]
pub mod snapshot;
mod store;
mod surface;
mod theme;
mod tokens;
mod widgets;

#[cfg(all(test, feature = "player"))]
mod tests;

pub use bundle::BUNDLE_FORMAT;
pub use bundle::BundleConfig;
pub use bundle::BundlePayload;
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
#[cfg(feature = "player")]
pub use player::PreviewApp;
#[cfg(feature = "player")]
pub use player::PreviewConfig;
#[cfg(feature = "player")]
pub use player::PreviewState;
#[cfg(feature = "player")]
pub use player::SubmitSink;
#[cfg(feature = "player")]
pub use player::ViewportMode;
#[cfg(all(feature = "player", target_arch = "wasm32"))]
pub use player::hobel_preview_catalog;
#[cfg(all(feature = "player", target_arch = "wasm32"))]
pub use player::hobel_preview_reload;
pub use store::WidgetStore;
pub use surface::HostReply;
pub use surface::PickPoint;
pub use surface::Picked;
pub use surface::PreviewHost;
pub use surface::PreviewSurface;
pub use surface::Source;
pub use surface::SurfaceError;
pub use surface::SurfaceOptions;
pub use surface::Viewport;
pub use surface::ViewportPlatform;
pub use theme::CustomTheme;
pub use theme::PreviewTheme;
pub use theme::ResolvedTheme;
pub use widgets::CustomWidget;
pub use widgets::PreviewRegistry;
pub use widgets::WidgetContext;

/// Browser entry of the generic `hobel-preview` player.
#[cfg(all(feature = "player-entry", target_arch = "wasm32"))]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    PreviewApp::new().run();
}
