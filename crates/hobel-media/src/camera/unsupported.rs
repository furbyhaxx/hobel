use hobel_core::machine::Attempt;

use super::{CameraConfig, Shared, machine::Failure};
use std::sync::Arc;

pub(super) fn start(shared: &Arc<Shared>, attempt: Attempt, _: CameraConfig) {
    shared.opened(attempt, Err(Failure::Unsupported));
}
