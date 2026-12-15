//! Snapshot change detection and bounded frame recording.

use std::collections::VecDeque;

use serde_json::{Value, json};

use crate::runtime::RuntimeCore;
use crate::runtime::input::arena::{ArenaTrace, Axis};

pub(super) const DEFAULT_FRAMES: usize = 240;
const BYTE_LIMIT: usize = 8 * 1024 * 1024;

// An arena can resolve between submissions, or without producing a frame at all.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct GestureLog {
    events: VecDeque<(f64, Gesture)>,
    dropped: usize,
}

#[derive(Clone, Debug, PartialEq)]
enum Gesture {
    Decision(ArenaTrace, Option<Box<str>>),
    Slop {
        mouse: bool,
        pointer: u64,
        axis: Axis,
    },
}

impl GestureLog {
    fn push(&mut self, clock: f64, event: Gesture) {
        if self.events.len() == crate::runtime::event_log::CAP {
            self.events.pop_front();
            self.dropped += 1;
        }
        self.events.push_back((clock * 1000.0, event));
    }

    pub(in crate::runtime) fn decision(
        &mut self,
        clock: f64,
        trace: ArenaTrace,
        path: Option<&str>,
    ) {
        // Keep exact paths or omit them: a truncated path could select a different element.
        let path = path.filter(|s| s.len() <= 1024).map(Box::from);
        self.push(clock, Gesture::Decision(trace, path));
    }

    pub(in crate::runtime) fn slop(&mut self, clock: f64, mouse: bool, pointer: u64, axis: Axis) {
        self.push(
            clock,
            Gesture::Slop {
                mouse,
                pointer,
                axis,
            },
        );
    }

    pub(super) fn json(self) -> Value {
        let source = |mouse| if mouse { "mouse" } else { "touch" };
        let events: Vec<_> = self.events.into_iter().map(|(t, event)| match event {
            Gesture::Decision(trace, path) => json!({
                "t": t, "source": source(trace.mouse), "pointer": trace.pointer,
                "id": trace.id.0, "node": trace.node.0, "path": path,
                "recognizer": format!("{:?}", trace.kind), "reason": format!("{:?}", trace.reason),
            }),
            Gesture::Slop { mouse, pointer, axis } => json!({
                "t": t, "source": source(mouse), "pointer": pointer,
                "reason": "Slop", "axis": format!("{axis:?}"),
            }),
        }).collect();
        let mut value = json!({"type": "GestureLog", "dropped": self.dropped});
        value["events"] = Value::Array(events);
        value
    }
}

pub(super) fn pick(rt: &RuntimeCore, x: f32, y: f32) -> Option<Value> {
    rt.element_at(x, y).map(|node| {
        json!({
            "path": node.path(), "key": node.key(), "rect": node.rect(), "local": node.local(),
        })
    })
}

pub(super) fn changed(previous: &mut Option<blake3::Hash>, tree: &mut Value) -> bool {
    let object = tree.as_object_mut().expect("tree object");
    let times = ["t", "anim_t", "surface"].map(|key| (key, object.remove(key)));
    let hash = blake3::hash(&serde_json::to_vec(object).expect("snapshot JSON"));
    for (key, value) in times {
        if let Some(value) = value {
            object.insert(key.into(), value);
        }
    }
    previous.replace(hash) != Some(hash)
}

pub(super) struct Probe {
    frames: VecDeque<Box<[u8]>>,
    bytes: usize,
    max_frames: usize,
    byte_limit: usize,
    recorder: Option<u64>,
}

impl Default for Probe {
    fn default() -> Self {
        Self {
            frames: VecDeque::new(),
            bytes: 0,
            max_frames: DEFAULT_FRAMES,
            byte_limit: BYTE_LIMIT,
            recorder: None,
        }
    }
}

impl Probe {
    pub(super) fn disconnect(&mut self, client: u64) {
        if self.recorder == Some(client) {
            self.recorder = None;
        }
    }

    pub(super) fn recording(&self) -> bool {
        self.recorder.is_some()
    }

    pub(super) fn record_frames(
        &mut self,
        client: u64,
        enabled: bool,
        max_frames: usize,
    ) -> Result<(), String> {
        if self.recorder.is_some_and(|owner| owner != client) {
            return Err("another client is recording".into());
        }
        if enabled {
            if !(1..=DEFAULT_FRAMES).contains(&max_frames) {
                return Err("max_frames must be 1..240".into());
            }
            self.frames.clear();
            self.bytes = 0;
            self.max_frames = max_frames;
        }
        self.recorder = enabled.then_some(client);
        Ok(())
    }

    pub(super) fn record(&mut self, frame: &Value) -> Result<(), serde_json::Error> {
        if !self.recording() {
            return Ok(());
        }
        let frame = serde_json::to_vec(frame)?.into_boxed_slice();
        if frame.len() > self.byte_limit {
            return Ok(());
        }
        self.bytes += frame.len();
        self.frames.push_back(frame);
        self.trim();
        Ok(())
    }

    pub(super) fn frame(&self, index: usize) -> Option<Value> {
        self.frames
            .get(index)
            .map(|bytes| serde_json::from_slice(bytes).expect("recorded frame is valid JSON"))
    }

    fn trim(&mut self) {
        while self.frames.len() > self.max_frames || self.bytes > self.byte_limit {
            let Some(frame) = self.frames.pop_front() else {
                break;
            };
            self.bytes -= frame.len();
        }
    }

    #[cfg(test)]
    pub(super) fn limits(&mut self, bytes: usize) {
        self.byte_limit = bytes;
        self.trim();
    }
}
