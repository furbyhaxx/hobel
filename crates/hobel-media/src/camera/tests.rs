use super::machine::{Effect, Event, Failure, State, step};
use super::*;
use crate::native_surface::synthetic;
use hobel_core::machine::Effects;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn stop_and_restart_fence_frames_and_open_results() {
    let mut state = State::Stopped;
    let mut seq = Seq::default();
    let a = seq.next();
    let b = seq.next();
    assert_eq!(
        step(&mut state, Event::Start(a)),
        Effects::one(Effect::Open(a))
    );
    assert_eq!(state.public(), CameraState::Starting);
    assert!(step(&mut state, Event::Frame(a)).is_empty());
    assert_eq!(
        step(&mut state, Event::Opened(a, Ok(()))),
        Effects::one(Effect::Wake)
    );
    assert_eq!(state.public(), CameraState::Running);
    assert_eq!(
        step(&mut state, Event::Frame(a)),
        Effects::one(Effect::Publish)
    );
    assert_eq!(
        step(&mut state, Event::Stop),
        Effects::one(Effect::Close(Some(a)))
    );
    assert!(
        step(
            &mut state,
            Event::Opened(a, Err(Failure::Failed("late error".into())))
        )
        .is_empty()
    );
    assert_eq!(state.public(), CameraState::Stopped);
    assert_eq!(
        step(&mut state, Event::Start(b)),
        Effects::one(Effect::Open(b))
    );
    assert!(step(&mut state, Event::Opened(a, Ok(()))).is_empty());
    assert!(step(&mut state, Event::Frame(a)).is_empty());
    assert_eq!(state.public(), CameraState::Starting);
    assert_eq!(
        step(&mut state, Event::Opened(b, Err(Failure::PermissionDenied))),
        Effects::one(Effect::Close(Some(b)))
    );
    assert_eq!(state.public(), CameraState::PermissionDenied);
    assert!(step(&mut state, Event::Frame(b)).is_empty());
}

#[test]
fn synthetic_stream_publishes_latest_frame_and_clears_on_stop() {
    let camera = CameraStream::synthetic(CameraConfig::default().facing(CameraFacing::Front));
    let copy = camera.clone();
    let wakes = Arc::new(AtomicUsize::new(0));
    let seen = wakes.clone();
    let surface = copy.surface().clone();
    camera.set_waker(Arc::new(move || {
        drop(surface.latest());
        seen.fetch_add(1, Ordering::Relaxed);
    }));
    assert!(camera.surface().is_mirrored());
    assert!(copy.push_synthetic_frame(synthetic(4, 2, 0)).is_err());
    camera.start();
    assert_eq!(copy.state(), CameraState::Running);
    let before = wakes.load(Ordering::Relaxed);
    copy.push_synthetic_frame(synthetic(4, 2, 0)).unwrap();
    let first = camera.surface().latest().unwrap();
    copy.push_synthetic_frame(synthetic(8, 6, 1)).unwrap();
    let latest = camera.surface().latest().unwrap();
    assert_eq!(latest.size, [8, 6]);
    assert!(latest.id > first.id);
    assert_eq!(wakes.load(Ordering::Relaxed), before + 2);
    copy.stop();
    assert_eq!(camera.state(), CameraState::Stopped);
    assert!(camera.surface().latest().is_none());
    assert!(camera.push_synthetic_frame(synthetic(4, 2, 0)).is_err());
}

#[cfg(not(any(
    target_os = "android",
    all(target_arch = "wasm32", feature = "web-video")
)))]
#[test]
fn unavailable_camera_can_be_stopped() {
    let camera = CameraStream::new(CameraConfig::default());
    camera.start();
    assert_eq!(camera.state(), CameraState::Unsupported);
    camera.stop();
    assert_eq!(camera.state(), CameraState::Stopped);
}

#[test]
fn camera_yuv_respects_chroma_pixel_and_row_stride() {
    use super::yuv::{Plane, bgra};
    let frame = bgra(
        [4, 2],
        [
            Plane {
                data: &[0, 50, 100, 200, 99, 1, 51, 101, 201],
                row: 5,
                pixel: 1,
            },
            Plane {
                data: &[128, 0, 255],
                row: 4,
                pixel: 2,
            },
            Plane {
                data: &[128, 0, 128],
                row: 4,
                pixel: 2,
            },
        ],
    )
    .unwrap();
    assert_eq!(
        &frame.planes[0][..16],
        &[
            0, 0, 0, 255, 50, 50, 50, 255, 255, 56, 100, 255, 255, 156, 200, 255
        ]
    );
    assert_eq!(&frame.planes[0][16..20], &[1, 1, 1, 255]);
}
