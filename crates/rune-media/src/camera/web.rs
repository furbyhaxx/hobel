#![forbid(unsafe_code)]

use std::rc::{Rc, Weak};

use js_sys::{Function, Object, Promise, Reflect};
use rune_core::machine::Attempt;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{HtmlVideoElement, MediaStream, MediaStreamTrack, MediaStreamTrackState, Window};

use super::{CameraConfig, CameraFacing, Shared, machine::Failure};

pub(super) struct Capture {
    video: HtmlVideoElement,
    stream: MediaStream,
}

impl Drop for Capture {
    fn drop(&mut self) {
        for track in tracks(&self.stream) {
            track.stop();
        }
        let _ = self.video.pause();
        self.video.set_src_object(None);
    }
}

pub(super) fn start(shared: &Rc<Shared>, attempt: Attempt, config: CameraConfig) {
    let shared = Rc::downgrade(shared);
    let request = request(config);
    spawn_local(async move {
        if let Err(failure) = capture(&shared, attempt, request).await
            && let Some(shared) = shared.upgrade()
        {
            shared.opened(attempt, Err(failure));
        }
    });
}

fn property(object: &JsValue, name: &str) -> Result<JsValue, JsValue> {
    Reflect::get(object, &name.into())
}

fn request(config: CameraConfig) -> Result<(Window, HtmlVideoElement, Promise), Failure> {
    let window = web_sys::window().ok_or(Failure::Unsupported)?;
    let document = window.document().ok_or(Failure::Unsupported)?;
    let video: HtmlVideoElement = document
        .create_element("video")
        .map_err(error)?
        .dyn_into()
        .map_err(|_| Failure::Unsupported)?;
    video.set_muted(true);
    video.set_attribute("playsinline", "").map_err(error)?;

    let navigator = property(window.as_ref(), "navigator").map_err(error)?;
    let media = property(&navigator, "mediaDevices").map_err(error)?;
    if media.is_null() || media.is_undefined() {
        return Err(Failure::Unsupported);
    }
    let get: Function = property(&media, "getUserMedia")
        .map_err(error)?
        .dyn_into()
        .map_err(|_| Failure::Unsupported)?;
    let facing = match config.facing {
        CameraFacing::Back => "environment",
        CameraFacing::Front => "user",
    };
    let constraints = Object::new();
    let video_constraints = Object::new();
    Reflect::set(&video_constraints, &"facingMode".into(), &facing.into()).map_err(error)?;
    for (key, value) in [
        ("width", config.width),
        ("height", config.height),
        ("frameRate", config.fps),
    ] {
        Reflect::set(&video_constraints, &key.into(), &value.into()).map_err(error)?;
    }
    Reflect::set(&constraints, &"video".into(), &video_constraints).map_err(error)?;
    let promise = get
        .call1(&media, &constraints)
        .map_err(error)?
        .dyn_into()
        .map_err(|_| Failure::Unsupported)?;
    Ok((window, video, promise))
}

async fn capture(
    weak: &Weak<Shared>,
    attempt: Attempt,
    request: Result<(Window, HtmlVideoElement, Promise), Failure>,
) -> Result<(), Failure> {
    let (window, video, promise) = request?;
    let stream: MediaStream = JsFuture::from(promise)
        .await
        .map_err(error)?
        .dyn_into()
        .map_err(error)?;
    let capture = Capture {
        video: video.clone(),
        stream,
    };
    let stream_tracks: Vec<_> = tracks(&capture.stream).collect();
    if stream_tracks.is_empty() {
        return Err(Failure::Unsupported);
    }
    {
        let Some(shared) = weak.upgrade().filter(|s| s.active(attempt)) else {
            return Ok(());
        };
        video.set_src_object(Some(&capture.stream));
        *shared.capture.borrow_mut() = Some((attempt, capture));
    }
    JsFuture::from(video.play().map_err(error)?)
        .await
        .map_err(error)?;

    let mut last = None;
    loop {
        {
            let Some(shared) = weak.upgrade().filter(|s| s.active(attempt)) else {
                return Ok(());
            };
            if stream_tracks
                .iter()
                .all(|track| track.ready_state() == MediaStreamTrackState::Ended)
            {
                return Err(Failure::Failed("browser camera stream ended".into()));
            }
            let size = [video.video_width(), video.video_height()];
            let time = video.current_time();
            if video.ready_state() >= 2 && !size.contains(&0) && last != Some(time) {
                if last.is_none() {
                    shared.opened(attempt, Ok(()));
                }
                if !shared
                    .publish(attempt, |id| {
                        shared.surface.push_web_video(video.clone(), size, id)
                    })
                    .map_err(Failure::Failed)?
                {
                    return Ok(());
                }
                last = Some(time);
            }
        }
        JsFuture::from(Promise::new(&mut |resolve, reject| {
            if let Err(error) = window.request_animation_frame(&resolve) {
                let _ = reject.call1(&JsValue::UNDEFINED, &error);
            }
        }))
        .await
        .map_err(error)?;
    }
}

fn tracks(stream: &MediaStream) -> impl Iterator<Item = MediaStreamTrack> {
    stream
        .get_tracks()
        .into_iter()
        .filter_map(|track| track.dyn_into().ok())
}

fn error(value: JsValue) -> Failure {
    match property(&value, "name")
        .ok()
        .and_then(|v| v.as_string())
        .as_deref()
    {
        Some("NotAllowedError" | "SecurityError") => Failure::PermissionDenied,
        Some("NotFoundError" | "NotSupportedError" | "OverconstrainedError") => {
            Failure::Unsupported
        }
        _ => Failure::Failed(
            property(&value, "message")
                .ok()
                .and_then(|v| v.as_string())
                .or_else(|| value.as_string())
                .unwrap_or_else(|| "browser camera request failed".into()),
        ),
    }
}
