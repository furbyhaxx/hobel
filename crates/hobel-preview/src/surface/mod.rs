//! Embeddable preview surfaces: a bundle's live screen inside any Hobel app.

mod error;
mod host;
mod pick;
mod preview_surface;
mod viewport;

#[cfg(test)]
mod surface_tests;

pub use error::SurfaceError;
pub use host::HostReply;
pub use host::PreviewHost;
pub use pick::PickPoint;
pub use pick::Picked;
pub use pick::Source;
pub use preview_surface::PreviewSurface;
pub use preview_surface::SurfaceOptions;
pub use viewport::Viewport;
pub use viewport::ViewportPlatform;
