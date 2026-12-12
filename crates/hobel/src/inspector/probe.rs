//! Snapshot change detection and bounded frame recording.

use std::collections::VecDeque;

use serde_json::{Value, json};

use crate::runtime::RuntimeCore;

pub(super) const DEFAULT_FRAMES: usize = 240;
const BYTE_LIMIT: usize = 8 * 1024 * 1024;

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
