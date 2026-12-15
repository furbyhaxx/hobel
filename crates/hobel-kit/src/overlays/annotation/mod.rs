//! Frozen-frame vector annotation and its input state machine.
#![forbid(unsafe_code)]

mod geometry;
mod machine;
mod view;

pub use geometry::FrameTransform;
pub use geometry::NormalizedBounds;
pub use machine::AnnotationEvent;
pub use machine::AnnotationMark;
pub use machine::AnnotationState;
pub use machine::AnnotationStatus;
pub use machine::HitTarget;
pub use machine::HitTester;
pub use machine::MarkState;
pub use machine::MarkTool;
pub use view::AnnotationOverlay;

#[cfg(test)]
mod annotation_tests;
