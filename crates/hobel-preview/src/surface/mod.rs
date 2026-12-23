//! Embeddable preview surfaces: a bundle's live screen inside any Hobel app.

mod error;
mod host;
mod preview_surface;
mod viewport;

#[cfg(test)]
mod surface_tests;

pub use error::SurfaceError;
pub use host::HostReply;
pub use host::PreviewHost;
pub use preview_surface::PreviewSurface;
pub use preview_surface::SurfaceOptions;
pub use viewport::Viewport;
pub use viewport::ViewportPlatform;
