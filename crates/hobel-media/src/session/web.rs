//! Web (`wasm32`) media controls via `navigator.mediaSession` using `js_sys::Reflect`
//! (no unstable `web-sys` MediaSession feature gates required).

use std::cell::RefCell;
use std::sync::{Arc, Weak};

use js_sys::{Array, Function, Object, Reflect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;

use super::{Inner, MediaAction, MediaMetadata, MediaPlaybackStatus};

const ACTIONS: &[&str] = &[
    "play",
    "pause",
    "stop",
    "seekbackward",
    "seekforward",
    "seekto",
    "previoustrack",
    "nexttrack",
];

type Handler = Closure<dyn FnMut(JsValue)>;

thread_local! {
    static HANDLERS: RefCell<Vec<Handler>> = const { RefCell::new(Vec::new()) };
}

pub(super) struct Native {
    duration: Option<f64>,
}

impl Native {
    pub(super) fn new(inner: &Arc<Inner>) -> Option<Self> {
        let session = media_session()?;
        let set_handler = get_fn(&session, "setActionHandler")?;
        let mut closures = Vec::with_capacity(ACTIONS.len());

        for &name in ACTIONS {
            let weak = Arc::downgrade(inner);
            let action_name = name;
            let closure = Closure::wrap(Box::new(move |details: JsValue| {
                handle_action(&weak, action_name, details);
            }) as Box<dyn FnMut(JsValue)>);
            set_handler.call2(&session, &JsValue::from_str(name), closure.as_ref()).ok();
            closures.push(closure);
        }

        HANDLERS.with(|slot| {
            *slot.borrow_mut() = closures;
        });

        Some(Self { duration: None })
    }

    pub(super) fn set_metadata(&mut self, meta: &MediaMetadata) {
        self.duration = meta.duration_secs();
        let Some(session) = media_session() else {
            return;
        };
        let Ok(ctor) = Reflect::get(&js_sys::global(), &JsValue::from_str("MediaMetadata")) else {
            return;
        };
        let Ok(ctor) = ctor.dyn_into::<Function>() else {
            return;
        };

        let init = Object::new();
        set(&init, "title", &JsValue::from_str(meta.title_str()));
        if let Some(artist) = meta.artist_str() {
            set(&init, "artist", &JsValue::from_str(artist));
        }
        if let Some(album) = meta.album_str() {
            set(&init, "album", &JsValue::from_str(album));
        }
        if let Some(url) = meta.artwork_url_str() {
            let item = Object::new();
            set(&item, "src", &JsValue::from_str(url));
            let list = Array::new();
            list.push(&item);
            set(&init, "artwork", &list);
        }

        let args = Array::of1(&init);
        if let Ok(obj) = Reflect::construct(&ctor, &args) {
            set(&session, "metadata", &obj);
        }
    }

    pub(super) fn set_playback(
        &mut self,
        status: MediaPlaybackStatus,
        position_secs: f64,
        rate: f64,
    ) {
        let Some(session) = media_session() else {
            return;
        };
        let state = match status {
            MediaPlaybackStatus::Playing => "playing",
            MediaPlaybackStatus::Paused => "paused",
            MediaPlaybackStatus::Stopped => "none",
        };
        set(&session, "playbackState", &JsValue::from_str(state));

        if status == MediaPlaybackStatus::Stopped {
            if let Some(set_pos) = get_fn(&session, "setPositionState") {
                set_pos.call0(&session).ok();
            }
            return;
        }
        if let (Some(duration), Some(set_pos)) =
            (self.duration, get_fn(&session, "setPositionState"))
        {
            let pos = Object::new();
            let clamped = position_secs.clamp(0.0, duration);
            set(&pos, "duration", &JsValue::from_f64(duration));
            set(&pos, "playbackRate", &JsValue::from_f64(rate));
            set(&pos, "position", &JsValue::from_f64(clamped));
            set_pos.call1(&session, &pos).ok();
        }
    }

    pub(super) fn set_skip_intervals(&mut self, _backward_secs: f64, _forward_secs: f64) {}

    pub(super) fn request_focus(&mut self) {}

    pub(super) fn abandon_focus(&mut self) {}

    pub(super) fn stop(&mut self) {
        let Some(session) = media_session() else {
            return;
        };
        set(&session, "playbackState", &JsValue::from_str("none"));
        if let Some(set_pos) = get_fn(&session, "setPositionState") {
            set_pos.call0(&session).ok();
        }
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        if let Some(session) = media_session()
            && let Some(set_handler) = get_fn(&session, "setActionHandler")
        {
            for &name in ACTIONS {
                set_handler.call2(&session, &JsValue::from_str(name), &JsValue::NULL).ok();
            }
        }
        HANDLERS.with(|slot| slot.borrow_mut().clear());
    }
}

fn set(target: &JsValue, key: &str, value: &JsValue) {
    Reflect::set(target, &JsValue::from_str(key), value).ok();
}

fn handle_action(weak: &Weak<Inner>, name: &str, details: JsValue) {
    let Some(inner) = weak.upgrade() else { return };
    let action = match name {
        "play" => MediaAction::Play,
        "pause" => MediaAction::Pause,
        "stop" => MediaAction::Stop,
        "previoustrack" => MediaAction::Previous,
        "nexttrack" => MediaAction::Next,
        "seekbackward" => {
            let offset =
                details_number(&details, "seekOffset").unwrap_or_else(|| inner.skip_intervals().0);
            MediaAction::SeekBy(-offset.abs())
        }
        "seekforward" => {
            let offset =
                details_number(&details, "seekOffset").unwrap_or_else(|| inner.skip_intervals().1);
            MediaAction::SeekBy(offset.abs())
        }
        "seekto" => {
            let Some(pos) = details_number(&details, "seekTime") else {
                return;
            };
            MediaAction::SeekTo(pos)
        }
        _ => return,
    };
    inner.push_os_action(action);
}

fn details_number(details: &JsValue, key: &str) -> Option<f64> {
    if details.is_null() || details.is_undefined() {
        return None;
    }
    Reflect::get(details, &JsValue::from_str(key))
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite())
}

fn media_session() -> Option<JsValue> {
    let nav = Reflect::get(&js_sys::global(), &JsValue::from_str("navigator")).ok()?;
    if nav.is_null() || nav.is_undefined() {
        return None;
    }
    let session = Reflect::get(&nav, &JsValue::from_str("mediaSession")).ok()?;
    if session.is_null() || session.is_undefined() {
        return None;
    }
    Some(session)
}

fn get_fn(target: &JsValue, name: &str) -> Option<Function> {
    Reflect::get(target, &JsValue::from_str(name))
        .ok()?
        .dyn_into::<Function>()
        .ok()
}
