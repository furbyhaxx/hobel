//! App-owned docking trees, tool stripes, and workspace rendering.
#![forbid(unsafe_code)]

mod codec;
mod maximise;
mod model;
mod ops;
mod stripe;
mod stripe_view;
mod view;

#[cfg(test)]
mod docking_tests;

pub use codec::DockCodecError;
pub use maximise::{LayoutSnapshot, MaximiseState, MaximiseTarget};
pub use model::{DockLayoutError, DockNode, DockNodeId, DockTabId, DockingModel};
pub use ops::DropZone;
pub use stripe::{
    DockRegion, StripeDragEvent, StripeDragState, StripeSlot, SwitchCollapsePolicy, ToolStripeModel, ToolWindowId,
};
pub use view::{DockContent, DockWorkspace, DockWorkspaceState, DockWorkspaceWords, ToolStripeItem};
