//! Linux media backend: pure-Rust audio playback (`rust_audio` over PulseAudio/ALSA) and
//! clear unsupported failure for video.

use super::rust_audio;
use super::{playback_enabled, Kind, MediaSource, Meta, Shared};
use crate::lock::lock;
use crate::native_surface::{ByteFrame, NativeSurface};
use hobel_core::time::Instant;
use std::sync::mpsc::SyncSender;
use std::sync::Arc;

const VIDEO_UNSUPPORTED: &str = "video playback isn't supported on this platform yet";

#[derive(Default)]
pub(crate) struct Native {
    wake: Option<SyncSender<()>>,
}

pub(super) fn enable() {}

pub(super) fn created(shared: &Arc<Shared>) {
    match shared.kind {
        Kind::Video => lock(&shared.ctl).fail(VIDEO_UNSUPPORTED.into()),
        Kind::Audio => {
            if playback_enabled() {
                drive(shared);
            }
        }
    }
}

pub(super) fn probe(
    _: &mut Native,
    source: &MediaSource,
    headers: &[(String, String)],
    kind: Kind,
) -> Result<Meta, String> {
    match kind {
        Kind::Video => Err(VIDEO_UNSUPPORTED.into()),
        Kind::Audio => rust_audio::probe_meta(source, headers),
    }
}

pub(super) fn decode(
    _: &mut Native,
    _: &MediaSource,
    _: &[(String, String)],
    _: f64,
) -> Result<(ByteFrame, f64), String> {
    Err(VIDEO_UNSUPPORTED.into())
}

pub(super) fn apply(shared: &Arc<Shared>) {
    if !playback_enabled() || shared.kind != Kind::Audio {
        return;
    }
    drive(shared);
}

pub(super) fn drive(shared: &Arc<Shared>) {
    if shared.kind != Kind::Audio {
        return;
    }
    let mut native = lock(&shared.native);
    if let Some(wake) = &native.wake {
        wake.try_send(()).ok();
        return;
    }
    if lock(&shared.ctl).failed() {
        return;
    }
    match rust_audio::spawn_worker(shared) {
        Ok(wake) => native.wake = Some(wake),
        Err(err) => {
            lock(&shared.ctl).fail(err);
            drop(native);
            shared.settle(true);
        }
    }
}

pub(super) fn preload(shared: &Arc<Shared>) {
    if shared.kind == Kind::Audio {
        drive(shared);
    }
}

pub(super) fn is_seeking(shared: &Shared) -> bool {
    shared.kind == Kind::Audio && lock(&shared.ctl).is_seeking()
}

pub(super) fn presented_time(_: &Shared) -> Option<f64> {
    None
}

pub(super) fn live_time(_: &Shared, _: bool) -> Option<f64> {
    None
}

pub(super) fn pull(_: &Arc<Shared>, _: &NativeSurface, _: Instant) -> bool {
    false
}

pub(super) fn due(_: &Shared) -> Option<Instant> {
    None
}
