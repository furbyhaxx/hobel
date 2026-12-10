use super::{AudioRouteDevice, AudioRouteError};

pub(super) fn list() -> Vec<AudioRouteDevice> {
    Vec::new()
}

pub(super) fn select(_: &str) -> Result<(), AudioRouteError> {
    Err(AudioRouteError::Unsupported)
}
