//! An ordered JSON inspector flow, executed on the caller's connection.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value, json};

use super::actions::{Action, Key, SemanticAction, Swipe, Target, selector};
use super::capture::{self, Burst, crop_rect};
use super::{Client, DEFAULT_SETTLE_MS};
use crate::CliError;

pub(super) fn run(client: &mut Client<'_>, path: &Path) -> Result<Value, CliError> {
    let file =
        File::open(path).map_err(|err| CliError::new(format!("{}: {err}", path.display())))?;
    let steps: Vec<Value> = serde_json::from_reader(BufReader::new(file)).map_err(|err| {
        CliError::usage(format!(
            "inspector script must be a JSON array of steps (line {}, column {})",
            err.line(),
            err.column()
        ))
    })?;
    let steps = steps
        .iter()
        .enumerate()
        .map(|(index, step)| Step::parse(step).map_err(|err| step_error(index, err)))
        .collect::<Result<Vec<_>, _>>()?;
    let results = steps
        .iter()
        .enumerate()
        .map(|(index, step)| step.run(client).map_err(|err| step_error(index, err)))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Value::Array(results))
}

fn step_error(index: usize, error: CliError) -> CliError {
    CliError::with_code(
        format!("inspector script step {}: {error}", index + 1),
        error.exit_code,
    )
}

enum Step {
    Input(Action),
    Wait(Duration),
    Settle(u64),
    Snapshot(Option<PathBuf>),
    Screenshot {
        out: PathBuf,
        crop: Option<[f64; 4]>,
    },
    Burst {
        capture: Burst,
        action: Option<Box<Step>>,
    },
    KeyControl {
        kind: &'static str,
        key: Option<String>,
    },
    MotionScale(f64),
}

impl Step {
    fn parse(step: &Value) -> Result<Self, CliError> {
        let fields = Fields(object(step)?);
        Ok(match fields.string("type")? {
            kind @ ("tap" | "double_tap") => Self::Input(Action::Tap {
                target: fields.target()?,
                double: kind == "double_tap",
            }),
            "scroll" => Self::Input(Action::Scroll {
                target: fields.target()?,
                dx: fields.float("dx")?,
                dy: fields.float("dy")?,
            }),
            "swipe" => {
                let mut swipe = Swipe::new(
                    tuple(fields.get("from")?, "from")?,
                    tuple(fields.get("to")?, "to")?,
                );
                swipe.configure(
                    fields.integer("steps", 1, 120)?.map(|n| n as u32),
                    fields.integer("duration_ms", 0, 59_000)?,
                );
                Self::Input(Action::Swipe(swipe))
            }
            "type" => Self::Input(Action::Type(fields.string("text")?.into())),
            "key" => {
                let key = Key {
                    name: fields.string("name")?.into(),
                    shift: fields.boolean("shift")?,
                    ctrl: fields.boolean("ctrl")?,
                    alt: fields.boolean("alt")?,
                    logo: fields.boolean("logo")?,
                    cmd: fields.boolean("cmd")?,
                    repeat: fields.boolean("repeat")?,
                };
                key.validate()?;
                Self::Input(Action::Key(key))
            }
            "action" => Self::Input(Action::invoke(
                parse_selector(fields.get("selector")?)?,
                SemanticAction::parse(fields.string("action")?)?,
                fields.optional_string("value")?.map(str::to_owned),
            )?),
            "wait" => {
                let ms = fields
                    .get("ms")?
                    .as_u64()
                    .ok_or_else(|| invalid("ms", "a nonnegative integer"))?;
                Self::Wait(Duration::from_millis(ms))
            }
            "settle" => Self::Settle(
                fields
                    .integer("timeout_ms", 0, 59_000)?
                    .unwrap_or(DEFAULT_SETTLE_MS),
            ),
            "snapshot" => Self::Snapshot(fields.optional_path("out")?),
            "screenshot" => Self::Screenshot {
                out: fields.path("out")?,
                crop: fields.crop()?,
            },
            "burst" => {
                let mut capture = Burst::new(fields.path("out")?);
                if let Some(frames) = fields.integer("frames", 1, 60)? {
                    capture.frames = frames as usize;
                }
                if let Some(cols) = fields.integer("cols", 1, 16)? {
                    capture.cols = cols as usize;
                }
                if let Some(gap) = fields.integer("gap", 0, 64)? {
                    capture.gap = gap as u32;
                }
                if let Some(ms) = fields.integer("duration_ms", 0, 59_000)? {
                    capture.duration_ms = ms;
                }
                capture.crop = fields.crop()?;
                let action = fields.0.get("action").map(Self::parse).transpose()?;
                if matches!(action, Some(Self::Burst { .. })) {
                    return Err(CliError::usage(
                        "cannot start an inspector burst inside an active burst",
                    ));
                }
                Self::Burst {
                    capture,
                    action: action.map(Box::new),
                }
            }
            kind @ ("highlight" | "hover") => Self::KeyControl {
                kind: if kind == "highlight" {
                    "Highlight"
                } else {
                    "Hover"
                },
                key: match fields.get("key")? {
                    Value::Null => None,
                    Value::String(key) if !key.is_empty() => Some(key.clone()),
                    _ => return Err(invalid("key", "a nonempty string or null")),
                },
            },
            "motion_scale" => {
                let scale = fields.float("scale")?;
                if !(0.1..=1.0).contains(&scale) {
                    return Err(invalid("scale", "between 0.1 and 1"));
                }
                Self::MotionScale(scale)
            }
            _ => return Err(CliError::usage("unknown inspector script step type")),
        })
    }

    fn run(&self, client: &mut Client<'_>) -> Result<Value, CliError> {
        match self {
            Self::Input(action) => action.run(client),
            Self::Wait(delay) => {
                std::thread::sleep(*delay);
                Ok(Value::Null)
            }
            Self::Settle(ms) => client.settle(*ms),
            Self::Snapshot(out) => {
                let result = client.snapshot()?;
                if let Some(out) = out {
                    capture::save_json(out, &result)?;
                }
                Ok(result)
            }
            Self::Screenshot { out, crop } => capture::screenshot(client, out, *crop),
            Self::Burst { capture, action } => {
                let (summary, _) = capture.run(client, |client| {
                    if let Some(action) = action {
                        action.run(client)?;
                    }
                    Ok(())
                })?;
                Ok(summary)
            }
            Self::KeyControl { kind, key } => client.key_control(kind, key.as_deref()),
            Self::MotionScale(scale) => client.motion_scale(*scale),
        }
    }
}

struct Fields<'a>(&'a Map<String, Value>);

impl<'a> Fields<'a> {
    fn get(&self, key: &str) -> Result<&'a Value, CliError> {
        self.0
            .get(key)
            .ok_or_else(|| CliError::usage(format!("inspector script step is missing {key}")))
    }

    fn string(&self, key: &str) -> Result<&'a str, CliError> {
        self.get(key)?
            .as_str()
            .ok_or_else(|| invalid(key, "a string"))
    }

    fn optional_string(&self, key: &str) -> Result<Option<&'a str>, CliError> {
        self.0
            .get(key)
            .map(|value| value.as_str().ok_or_else(|| invalid(key, "a string")))
            .transpose()
    }

    fn path(&self, key: &str) -> Result<PathBuf, CliError> {
        let path = self.string(key)?;
        if path.is_empty() {
            return Err(invalid(key, "a nonempty path"));
        }
        Ok(path.into())
    }

    fn optional_path(&self, key: &str) -> Result<Option<PathBuf>, CliError> {
        self.0.contains_key(key).then(|| self.path(key)).transpose()
    }

    fn boolean(&self, key: &str) -> Result<bool, CliError> {
        self.0.get(key).map_or(Ok(false), |value| {
            value.as_bool().ok_or_else(|| invalid(key, "a boolean"))
        })
    }

    fn float(&self, key: &str) -> Result<f64, CliError> {
        self.get(key)?
            .as_f64()
            .ok_or_else(|| invalid(key, "a finite number"))
    }

    fn integer(&self, key: &str, min: u64, max: u64) -> Result<Option<u64>, CliError> {
        self.0
            .get(key)
            .map(|value| {
                value
                    .as_u64()
                    .filter(|n| (min..=max).contains(n))
                    .ok_or_else(|| {
                        CliError::usage(format!("{key} must be an integer between {min} and {max}"))
                    })
            })
            .transpose()
    }

    fn crop(&self) -> Result<Option<[f64; 4]>, CliError> {
        self.0
            .get("crop")
            .filter(|crop| !crop.is_null())
            .map(|crop| crop_rect(tuple(crop, "crop")?))
            .transpose()
    }

    fn target(&self) -> Result<Target, CliError> {
        match self.0.get("target") {
            Some(Value::String(spec)) => Target::parse(spec),
            Some(value @ Value::Array(_)) => Ok(Target::Point(tuple(value, "target")?)),
            Some(value) => Fields(object(value)?).target_fields(),
            None => self.target_fields(),
        }
    }

    fn target_fields(&self) -> Result<Target, CliError> {
        if self.0.contains_key("x") || self.0.contains_key("y") {
            return Ok(Target::Point([self.float("x")?, self.float("y")?]));
        }
        Ok(Target::Selector(
            if let Some(value) = self.0.get("selector") {
                parse_selector(value)?
            } else {
                self.selector_fields()?
            },
        ))
    }

    fn selector_fields(&self) -> Result<Value, CliError> {
        let mut fields = Map::new();
        for key in ["key", "role", "name", "text"] {
            if let Some(value) = self.optional_string(key)? {
                if value.is_empty() {
                    return Err(invalid(key, "a nonempty string"));
                }
                fields.insert(key.into(), json!(value));
            }
        }
        if fields.is_empty() {
            return Err(CliError::usage("selector needs a key, role, name or text"));
        }
        if self.0.contains_key("include_hidden") {
            fields.insert(
                "include_hidden".into(),
                Value::Bool(self.boolean("include_hidden")?),
            );
        }
        Ok(Value::Object(fields))
    }
}

fn parse_selector(value: &Value) -> Result<Value, CliError> {
    match value {
        Value::String(spec) => selector(spec),
        other => Fields(object(other)?).selector_fields(),
    }
}

fn object(value: &Value) -> Result<&Map<String, Value>, CliError> {
    value
        .as_object()
        .ok_or_else(|| CliError::usage("expected an inspector script object"))
}

fn tuple<const N: usize>(value: &Value, key: &str) -> Result<[f64; N], CliError> {
    let error = || CliError::usage(format!("{key} needs an array of {N} finite numbers"));
    let array = value
        .as_array()
        .filter(|array| array.len() == N)
        .ok_or_else(error)?;
    let mut nums = [0.0; N];
    for (num, value) in nums.iter_mut().zip(array) {
        *num = value.as_f64().ok_or_else(error)?;
    }
    Ok(nums)
}

fn invalid(field: &str, expected: &str) -> CliError {
    CliError::usage(format!("inspector script field {field} must be {expected}"))
}
