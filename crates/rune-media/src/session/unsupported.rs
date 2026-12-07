//! No-op fallback backend for platforms without OS media-session integration.

use std::sync::Arc;

use super::{Inner, MediaMetadata, MediaPlaybackStatus};

pub(super) struct Native;

impl Native {
    pub(super) fn new(_inner: &Arc<Inner>) -> Option<Self> {
        None
    }

    pub(super) fn set_metadata(&mut self, _meta: &MediaMetadata) {}

    pub(super) fn set_playback(
        &mut self,
        _status: MediaPlaybackStatus,
        _position_secs: f64,
        _rate: f64,
    ) {
    }

    pub(super) fn set_skip_intervals(&mut self, _backward_secs: f64, _forward_secs: f64) {}

    pub(super) fn request_focus(&mut self) {}

    pub(super) fn abandon_focus(&mut self) {}

    pub(super) fn stop(&mut self) {}
}
