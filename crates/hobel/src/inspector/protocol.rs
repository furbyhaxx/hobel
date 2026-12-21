//! Versioned JSON messages for a local inspector connection.

use serde_json::{Value, json};

pub(super) const VERSION: u64 = 1;

pub(crate) type Crop = Option<[f32; 4]>;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Request {
    Snapshot,
    PreviewFill(Option<(String, String)>),
    Flash { layout: bool, repaint: bool },
    PickAt {
        x: f64,
        y: f64,
    },
    Highlight {
        key: Option<String>,
    },
    Hover {
        key: Option<String>,
    },
    SetMotionScale {
        scale: f64,
    },
    RecordFrames {
        enabled: bool,
        max_frames: usize,
    },
    RecordGestures {
        enabled: bool,
    },
    GetFrame {
        index: usize,
    },
    Screenshot {
        crop: Crop,
    },
    RecordBurst {
        enabled: bool,
        max_frames: usize,
        crop: Crop,
    },
    GetBurstFrame {
        index: usize,
    },
    GetBurstStrip {
        cols: usize,
        gap: u32,
    },
    Query {
        selector: Selector,
    },
    Input(Input),
    InvokeAction {
        selector: Selector,
        action: accesskit::Action,
        value: Option<String>,
    },
    Status,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Selector {
    pub(super) key: Option<String>,
    pub(super) role: Option<String>,
    pub(super) name: Option<String>,
    pub(super) text: Option<String>,
    pub(super) include_hidden: bool,
}

impl Selector {
    fn parse(value: &Value) -> Result<Self, String> {
        let selector = Self {
            key: optional_string(value, "key")?,
            role: optional_string(value, "role")?,
            name: optional_string(value, "name")?,
            text: optional_string(value, "text")?,
            include_hidden: flag(value, "include_hidden")?,
        };
        if [
            &selector.key,
            &selector.role,
            &selector.name,
            &selector.text,
        ]
        .iter()
        .all(|s| s.is_none())
        {
            return Err("selector must specify key, role, name, or text".into());
        }
        Ok(selector)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    Point([f32; 2]),
    Selector(Selector),
}

impl Target {
    fn parse(value: &Value) -> Result<Self, String> {
        match (value.get("selector"), value.get("x"), value.get("y")) {
            (Some(selector), None, None) => Ok(Self::Selector(Selector::parse(selector)?)),
            (None, Some(_), Some(_)) => Ok(Self::Point([
                point_number(value, "x")?,
                point_number(value, "y")?,
            ])),
            _ => Err("target must specify x and y, or a selector".into()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Input {
    Tap {
        target: Target,
        count: u8,
    },
    Pointer {
        phase: crate::TouchPhase,
        point: [f32; 2],
        id: u64,
    },
    Scroll {
        target: Target,
        delta: [f32; 2],
    },
    TypeText(String),
    Key {
        event: crate::KeyEvent,
        repeat: bool,
    },
}

impl Input {
    fn parse(value: &Value) -> Result<Self, String> {
        let target = || Target::parse(&value["target"]);
        match value["action"].as_str() {
            Some("tap") => Ok(Self::Tap {
                target: target()?,
                count: 1,
            }),
            Some("double_tap") => Ok(Self::Tap {
                target: target()?,
                count: 2,
            }),
            Some("pointer") => Ok(Self::Pointer {
                phase: match value["phase"].as_str() {
                    Some("down") => crate::TouchPhase::Started,
                    Some("move") => crate::TouchPhase::Moved,
                    Some("up") => crate::TouchPhase::Ended,
                    Some("cancel") => crate::TouchPhase::Cancelled,
                    _ => return Err("invalid pointer phase".into()),
                },
                point: [point_number(value, "x")?, point_number(value, "y")?],
                id: optional(value, "id", Value::as_u64)?.unwrap_or(0),
            }),
            Some("scroll") => Ok(Self::Scroll {
                target: target()?,
                delta: [point_number(value, "dx")?, point_number(value, "dy")?],
            }),
            Some("type") => Ok(Self::TypeText(string(value, "text")?)),
            Some("key") => {
                let name = field(value, "name", Value::as_str)?;
                let key = crate::tooling::key_names::key_named(name)
                    .or_else(|| crate::input::key_table::key_from_alias(name))
                    .ok_or("unknown key name")?;
                let mods = crate::input::key_table::mods_from_script(
                    flag(value, "shift")?,
                    flag(value, "ctrl")?,
                    flag(value, "alt")?,
                    flag(value, "logo")?,
                    flag(value, "cmd")?,
                );
                Ok(Self::Key {
                    event: crate::KeyEvent { key, mods },
                    repeat: flag(value, "repeat")?,
                })
            }
            _ => Err("unknown input action".into()),
        }
    }
}

fn field<'a, T>(
    value: &'a Value,
    name: &str,
    parse: impl FnOnce(&'a Value) -> Option<T>,
) -> Result<T, String> {
    value
        .get(name)
        .and_then(parse)
        .ok_or_else(|| format!("invalid {name}"))
}

fn optional<'a, T>(
    value: &'a Value,
    name: &str,
    parse: impl FnOnce(&'a Value) -> Option<T>,
) -> Result<Option<T>, String> {
    if value.get(name).is_none() {
        Ok(None)
    } else {
        field(value, name, parse).map(Some)
    }
}

fn string(value: &Value, name: &str) -> Result<String, String> {
    field(value, name, |v| v.as_str().map(str::to_owned))
}

fn optional_string(value: &Value, name: &str) -> Result<Option<String>, String> {
    optional(value, name, |v| v.as_str().map(str::to_owned))
}

fn flag(value: &Value, name: &str) -> Result<bool, String> {
    Ok(optional(value, name, Value::as_bool)?.unwrap_or(false))
}

fn number(value: &Value) -> Option<f64> {
    value.as_f64().filter(|x| x.is_finite())
}

fn point_number(value: &Value, name: &str) -> Result<f32, String> {
    field(value, name, |v| {
        number(v).map(|x| x as f32).filter(|x| x.is_finite())
    })
}

fn crop(value: &Value) -> Result<Crop, String> {
    let Some(raw) = value.get("crop").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let Some(values) = raw.as_array().filter(|v| v.len() == 4) else {
        return Err("invalid crop".into());
    };
    let mut crop = [0.0; 4];
    for (dst, value) in crop.iter_mut().zip(values) {
        *dst = number(value).ok_or("invalid crop")? as f32;
    }
    let [x, y, w, h] = crop;
    if w <= 0.0 || h <= 0.0 || !(x + w).is_finite() || !(y + h).is_finite() {
        return Err("invalid crop".into());
    }
    Ok(Some(crop))
}

fn index(value: &Value) -> Option<usize> {
    value.as_u64().and_then(|n| usize::try_from(n).ok())
}

fn bounded(
    value: &Value,
    name: &str,
    default: usize,
    range: std::ops::RangeInclusive<usize>,
) -> Result<usize, String> {
    let count = optional(value, name, index)?.unwrap_or(default);
    if range.contains(&count) {
        Ok(count)
    } else {
        Err(format!("invalid {name}"))
    }
}

fn kind<'a>(value: &'a Value, missing: &str) -> Result<&'a str, String> {
    if value.get("version").and_then(Value::as_u64) != Some(VERSION) {
        return Err("unsupported inspector protocol version".into());
    }
    value
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| missing.into())
}

impl Request {
    pub(super) fn parse(value: &Value) -> Result<Self, String> {
        let kind = kind(value, "missing request type")?;
        let key = || match value.get("key") {
            Some(Value::Null) => Ok(None),
            Some(Value::String(key)) => Ok(Some(key.clone())),
            _ => Err("invalid key".to_owned()),
        };
        let selector = || Selector::parse(&value["selector"]);
        match kind {
            "PreviewFill" => match value.get("fill") {
                Some(Value::Null) => Ok(Self::PreviewFill(None)),
                Some(Value::String(s)) if s.is_ascii() && crate::color::hex(s).is_some() =>
                    Ok(Self::PreviewFill(Some((string(value,"path")?, s.clone())))),
                _ => Err("invalid fill color".into()),
            },
            "Flash" => Ok(Self::Flash {
                layout: field(value, "layout", Value::as_bool)?,
                repaint: field(value, "repaint", Value::as_bool)?,
            }),
            "Snapshot" => Ok(Self::Snapshot),
            "PickAt" => Ok(Self::PickAt {
                x: field(value, "x", number)?,
                y: field(value, "y", number)?,
            }),
            "Highlight" => Ok(Self::Highlight { key: key()? }),
            "Hover" => Ok(Self::Hover { key: key()? }),
            "SetMotionScale" => {
                let scale = field(value, "scale", number)?;
                if !(0.1..=1.0).contains(&scale) {
                    return Err("invalid scale".into());
                }
                Ok(Self::SetMotionScale { scale })
            }
            "RecordFrames" => Ok(Self::RecordFrames {
                enabled: field(value, "enabled", Value::as_bool)?,
                max_frames: optional(value, "max_frames", index)?
                    .unwrap_or(super::probe::DEFAULT_FRAMES),
            }),
            "RecordGestures" => Ok(Self::RecordGestures {
                enabled: field(value, "enabled", Value::as_bool)?,
            }),
            "GetFrame" => Ok(Self::GetFrame {
                index: field(value, "index", index)?,
            }),
            "Screenshot" => Ok(Self::Screenshot { crop: crop(value)? }),
            "RecordBurst" => Ok(Self::RecordBurst {
                enabled: field(value, "enabled", Value::as_bool)?,
                max_frames: bounded(value, "max_frames", 24, 1..=60)?,
                crop: crop(value)?,
            }),
            "GetBurstFrame" => Ok(Self::GetBurstFrame {
                index: field(value, "index", index)?,
            }),
            "GetBurstStrip" => Ok(Self::GetBurstStrip {
                cols: bounded(value, "cols", 4, 1..=16)?,
                gap: bounded(value, "gap", 4, 0..=64)? as u32,
            }),
            "Query" => Ok(Self::Query {
                selector: selector()?,
            }),
            "Input" => Ok(Self::Input(Input::parse(value)?)),
            "InvokeAction" => {
                use accesskit::Action;
                let action = match value["action"].as_str() {
                    Some("click") => Action::Click,
                    Some("focus") => Action::Focus,
                    Some("blur") => Action::Blur,
                    Some("set_value") => Action::SetValue,
                    Some("increment") => Action::Increment,
                    Some("decrement") => Action::Decrement,
                    Some("scroll_into_view") => Action::ScrollIntoView,
                    Some("expand") => Action::Expand,
                    Some("collapse") => Action::Collapse,
                    _ => return Err("invalid semantic action".into()),
                };
                let data = optional_string(value, "value")?;
                if action == Action::SetValue && data.is_none() {
                    return Err("set_value requires value".into());
                }
                Ok(Self::InvokeAction {
                    selector: selector()?,
                    action,
                    value: data,
                })
            }
            "Status" => Ok(Self::Status),
            _ => Err(format!("unknown request type {kind:?}")),
        }
    }

    #[cfg(test)]
    pub(super) fn json(&self) -> Value {
        let mut value = match self {
            Self::PreviewFill(Some((path,fill))) => json!({"type":"PreviewFill","path":path,"fill":fill}),
            Self::PreviewFill(None) => json!({"type":"PreviewFill","fill":null}),
            Self::Flash {layout,repaint} => json!({"type":"Flash","layout":layout,"repaint":repaint}),
            Self::Snapshot => json!({"type": "Snapshot"}),
            Self::PickAt { x, y } => json!({"type": "PickAt", "x": x, "y": y}),
            Self::Highlight { key } => json!({"type": "Highlight", "key": key}),
            Self::Hover { key } => json!({"type": "Hover", "key": key}),
            Self::SetMotionScale { scale } => json!({"type": "SetMotionScale", "scale": scale}),
            Self::RecordFrames {
                enabled,
                max_frames,
            } => json!({"type": "RecordFrames", "enabled": enabled, "max_frames": max_frames}),
            Self::RecordGestures { enabled } => json!({"type": "RecordGestures", "enabled": enabled}),
            Self::GetFrame { index } => json!({"type": "GetFrame", "index": index}),
            _ => unreachable!("legacy request test helper"),
        };
        value["version"] = VERSION.into();
        value
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Response {
    TreeSnapshot(Value),
    PickedNode(Option<Value>),
    FrameRecord(Value),
    GestureLog(super::probe::GestureLog),
    Ack,
    Error(String),
    Screenshot {
        image: Image,
        count: Option<usize>,
    },
    BurstStatus {
        count: usize,
        dropped: usize,
    },
    BurstFrame {
        index: usize,
        image: Image,
        frame: Value,
    },
    QueryResult(Vec<Match>),
    InputResult(InputResult),
    Status {
        animating: bool,
        needs_frame: bool,
        reasons: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Image {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) scale: f32,
    pub(super) png_base64: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Match {
    pub(super) key: Option<String>,
    pub(super) path: String,
    pub(super) role: &'static str,
    pub(super) name: Option<String>,
    pub(super) text: Option<String>,
    pub(super) rect: [f32; 4],
    pub(super) visible: [f32; 4],
    pub(super) center: [f32; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct InputResult {
    pub(super) point: Option<[f32; 2]>,
    pub(super) key: Option<Option<String>>,
    pub(super) path: Option<String>,
    pub(super) accepted: Option<bool>,
}

impl Response {
    #[cfg(test)]
    pub(super) fn parse(value: &Value) -> Result<Self, String> {
        match kind(value, "missing response type")? {
            "TreeSnapshot" => Ok(Self::TreeSnapshot(
                value.get("tree").ok_or("missing tree")?.clone(),
            )),
            "PickedNode" => {
                let node = value.get("node").ok_or("missing node")?;
                Ok(Self::PickedNode((!node.is_null()).then(|| node.clone())))
            }
            "FrameRecord" => Ok(Self::FrameRecord(
                value.get("frame").ok_or("missing frame")?.clone(),
            )),
            "Ack" => Ok(Self::Ack),
            "Error" => Ok(Self::Error(string(value, "message")?)),
            kind => Err(format!("unknown response type {kind:?}")),
        }
    }

    pub(super) fn json(self) -> Value {
        let mut value = match self {
            Self::TreeSnapshot(tree) => {
                let mut value = json!({"type": "TreeSnapshot"});
                value["tree"] = tree;
                value
            }
            Self::PickedNode(node) => json!({"type": "PickedNode", "node": node}),
            Self::FrameRecord(frame) => json!({"type": "FrameRecord", "frame": frame}),
            Self::GestureLog(log) => log.json(),
            Self::Ack => json!({"type": "Ack"}),
            Self::Error(message) => json!({"type": "Error", "message": message}),
            Self::Screenshot { image, count } => {
                let mut value = image_json("Screenshot", image);
                if let Some(count) = count {
                    value["count"] = count.into();
                }
                value
            }
            Self::BurstStatus { count, dropped } => {
                json!({"type": "BurstStatus", "count": count, "dropped": dropped})
            }
            Self::BurstFrame {
                index,
                image,
                frame,
            } => {
                let mut value = image_json("BurstFrame", image);
                value["index"] = index.into();
                value["frame"] = frame;
                value
            }
            Self::QueryResult(matches) => {
                let matches: Vec<_> = matches.into_iter().map(|m| json!({
                    "key": m.key, "path": m.path, "role": m.role, "name": m.name,
                    "text": m.text, "rect": m.rect, "visible": m.visible, "center": m.center,
                })).collect();
                json!({"type": "QueryResult", "matches": matches})
            }
            Self::InputResult(result) => {
                let mut value = json!({"type": "InputResult"});
                if let Some(point) = result.point {
                    value["point"] = json!(point);
                }
                if let Some(key) = result.key {
                    value["key"] = json!(key);
                }
                if let Some(path) = result.path {
                    value["path"] = path.into();
                }
                if let Some(accepted) = result.accepted {
                    value["accepted"] = accepted.into();
                }
                value
            }
            Self::Status {
                animating,
                needs_frame,
                reasons,
            } => {
                json!({"type": "Status", "animating": animating, "needs_frame": needs_frame, "reasons": reasons})
            }
        };
        value["version"] = VERSION.into();
        value
    }
}

fn image_json(kind: &'static str, image: Image) -> Value {
    let mut value =
        json!({"type": kind, "width": image.width, "height": image.height, "scale": image.scale});
    value["png_base64"] = image.png_base64.into();
    value
}
