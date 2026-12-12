//! Versioned JSON messages for a local inspector connection.

use serde_json::{Value, json};

pub(super) const VERSION: u64 = 1;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Request {
    Snapshot,
    PickAt { x: f64, y: f64 },
    Highlight { key: Option<String> },
    Hover { key: Option<String> },
    SetMotionScale { scale: f64 },
    RecordFrames { enabled: bool, max_frames: usize },
    GetFrame { index: usize },
}

impl Request {
    pub(super) fn parse(value: &Value) -> Result<Self, String> {
        if value.get("version").and_then(Value::as_u64) != Some(VERSION) {
            return Err("unsupported inspector protocol version".into());
        }
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .ok_or("missing request type")?;
        let number = |name: &str| {
            value
                .get(name)
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite())
                .ok_or_else(|| format!("invalid {name}"))
        };
        let index = |name: &str| {
            value
                .get(name)
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
                .ok_or_else(|| format!("invalid {name}"))
        };
        let key = || match value.get("key") {
            Some(Value::Null) => Ok(None),
            Some(Value::String(key)) => Ok(Some(key.clone())),
            _ => Err("invalid key".to_owned()),
        };
        match kind {
            "Snapshot" => Ok(Self::Snapshot),
            "PickAt" => Ok(Self::PickAt {
                x: number("x")?,
                y: number("y")?,
            }),
            "Highlight" => Ok(Self::Highlight { key: key()? }),
            "Hover" => Ok(Self::Hover { key: key()? }),
            "SetMotionScale" => {
                let scale = number("scale")?;
                if !(0.1..=1.0).contains(&scale) {
                    return Err("invalid scale".into());
                }
                Ok(Self::SetMotionScale { scale })
            }
            "RecordFrames" => Ok(Self::RecordFrames {
                enabled: value
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .ok_or("invalid enabled")?,
                max_frames: if value.get("max_frames").is_none() {
                    super::probe::DEFAULT_FRAMES
                } else {
                    index("max_frames")?
                },
            }),
            "GetFrame" => Ok(Self::GetFrame {
                index: index("index")?,
            }),
            _ => Err(format!("unknown request type {kind:?}")),
        }
    }

    #[cfg(test)]
    pub(super) fn json(&self) -> Value {
        let mut value = match self {
            Self::Snapshot => json!({"type": "Snapshot"}),
            Self::PickAt { x, y } => json!({"type": "PickAt", "x": x, "y": y}),
            Self::Highlight { key } => json!({"type": "Highlight", "key": key}),
            Self::Hover { key } => json!({"type": "Hover", "key": key}),
            Self::SetMotionScale { scale } => json!({"type": "SetMotionScale", "scale": scale}),
            Self::RecordFrames {
                enabled,
                max_frames,
            } => json!({"type": "RecordFrames", "enabled": enabled, "max_frames": max_frames}),
            Self::GetFrame { index } => json!({"type": "GetFrame", "index": index}),
        };
        value["version"] = VERSION.into();
        value
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Response {
    TreeSnapshot(Value),
    PickedNode(Option<Value>),
    FrameRecord(Value),
    Ack,
    Error(String),
}

impl Response {
    #[cfg(test)]
    pub(super) fn parse(value: &Value) -> Result<Self, String> {
        if value.get("version").and_then(Value::as_u64) != Some(VERSION) {
            return Err("unsupported inspector protocol version".into());
        }
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .ok_or("missing response type")?;
        match kind {
            "TreeSnapshot" => Ok(Self::TreeSnapshot(
                value.get("tree").ok_or("missing tree")?.clone(),
            )),
            "PickedNode" => Ok(Self::PickedNode(
                match value.get("node").ok_or("missing node")? {
                    Value::Null => None,
                    node => Some(node.clone()),
                },
            )),
            "FrameRecord" => Ok(Self::FrameRecord(
                value.get("frame").ok_or("missing frame")?.clone(),
            )),
            "Ack" => Ok(Self::Ack),
            "Error" => Ok(Self::Error(
                value
                    .get("message")
                    .and_then(Value::as_str)
                    .ok_or("missing message")?
                    .to_owned(),
            )),
            _ => Err(format!("unknown response type {kind:?}")),
        }
    }

    pub(super) fn json(&self) -> Value {
        let mut value = match self {
            Self::TreeSnapshot(tree) => json!({"type": "TreeSnapshot", "tree": tree}),
            Self::PickedNode(node) => json!({"type": "PickedNode", "node": node}),
            Self::FrameRecord(frame) => json!({"type": "FrameRecord", "frame": frame}),
            Self::Ack => json!({"type": "Ack"}),
            Self::Error(message) => json!({"type": "Error", "message": message}),
        };
        value["version"] = VERSION.into();
        value
    }
}
