//! Parse and send inspector input.

use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

use super::Client;
use crate::{CliError, monotonic_now};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum InlineAction {
    Input(Action),
    Script(PathBuf),
}

impl From<Action> for InlineAction {
    fn from(action: Action) -> Self {
        Self::Input(action)
    }
}

#[derive(Clone, PartialEq)]
pub(crate) enum Action {
    Tap {
        target: Target,
        double: bool,
    },
    Scroll {
        target: Target,
        dx: f64,
        dy: f64,
    },
    Swipe(Swipe),
    Type(String),
    Key(Key),
    Invoke {
        selector: Value,
        action: SemanticAction,
        value: Option<String>,
    },
}

impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Tap { .. } => "Tap",
            Self::Scroll { .. } => "Scroll",
            Self::Swipe(_) => "Swipe",
            Self::Type(_) => "Type(<redacted>)",
            Self::Key(_) => "Key",
            Self::Invoke { .. } => "Invoke",
        })
    }
}

impl Action {
    pub(crate) fn key_combo(combo: &str) -> Result<Self, CliError> {
        let mut key = Key::default();
        let mut parts = combo.split('+').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                key.name = part.into();
            } else {
                match part.to_ascii_lowercase().as_str() {
                    "shift" => key.shift = true,
                    "ctrl" | "control" => key.ctrl = true,
                    "alt" | "option" => key.alt = true,
                    "logo" | "meta" | "super" => key.logo = true,
                    "cmd" | "command" => key.cmd = true,
                    _ => return Err(CliError::usage("invalid --key modifier")),
                }
            }
        }
        key.validate()?;
        Ok(Self::Key(key))
    }

    pub(crate) fn invoke(
        selector: Value,
        action: SemanticAction,
        value: Option<String>,
    ) -> Result<Self, CliError> {
        if value.is_none() && action == SemanticAction::SetValue {
            return Err(CliError::usage("set_value requires a value"));
        }
        Ok(Self::Invoke {
            selector,
            action,
            value,
        })
    }

    pub(super) fn run(&self, client: &mut Client<'_>) -> Result<Value, CliError> {
        let request = match self {
            Self::Tap { target, double } => {
                let action = if *double { "double_tap" } else { "tap" };
                json!({"version":1,"type":"Input","action":action,"target":target.wire()})
            }
            Self::Scroll { target, dx, dy } => {
                json!({"version":1,"type":"Input","action":"scroll","target":target.wire(),"dx":dx,"dy":dy})
            }
            Self::Swipe(swipe) => return swipe.run(client),
            Self::Type(text) => {
                let request = json!({"version":1,"type":"Input","action":"type","text":text});
                return client
                    .request(request, "InputResult")
                    .map_err(|_| CliError::new("inspector text input failed"));
            }
            Self::Key(key) => key.wire(),
            Self::Invoke {
                selector,
                action,
                value,
            } => {
                let mut request = json!({"version":1,"type":"InvokeAction","selector":selector,"action":action.name()});
                if let Some(value) = value {
                    request["value"] = json!(value);
                    return client
                        .request(request, "InputResult")
                        .map_err(|_| CliError::new("inspector set_value action failed"));
                }
                request
            }
        };
        client.request(request, "InputResult")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    Point([f64; 2]),
    Selector(Value),
}

impl Target {
    pub(crate) fn parse(spec: &str) -> Result<Self, CliError> {
        if !["key:", "text:", "role:"]
            .iter()
            .any(|prefix| spec.starts_with(prefix))
            && spec.contains(',')
        {
            return Ok(Self::Point(coordinates(spec, "target")?));
        }
        Ok(Self::Selector(selector(spec)?))
    }

    fn wire(&self) -> Value {
        match self {
            Self::Point([x, y]) => json!({"x":x,"y":y}),
            Self::Selector(selector) => json!({"selector":selector}),
        }
    }
}

pub(crate) fn selector(spec: &str) -> Result<Value, CliError> {
    if let Some(spec) = spec.strip_prefix("role:") {
        return role(spec);
    }
    let (field, value) = if let Some(text) = spec.strip_prefix("text:") {
        ("text", text)
    } else if let Some(key) = spec.strip_prefix("key:") {
        ("key", key)
    } else {
        ("key", spec)
    };
    if field == "key"
        && spec == value
        && spec.split_once(',').is_some_and(|(x, y)| {
            x.trim().parse::<f64>().is_ok() && y.trim().parse::<f64>().is_ok()
        })
    {
        return Err(CliError::usage(
            "expected a selector, not coordinates; use key: for a coordinate-like key",
        ));
    }
    if value.is_empty() {
        return Err(CliError::usage(
            "selector needs a nonempty key, role or text",
        ));
    }
    Ok(json!({(field):value}))
}

pub(crate) fn role(spec: &str) -> Result<Value, CliError> {
    let (role, name) = spec
        .split_once(':')
        .map_or((spec, None), |(role, name)| (role, Some(name)));
    if role.is_empty() || name == Some("") {
        return Err(CliError::usage("expected a nonempty role[:name]"));
    }
    Ok(if let Some(name) = name {
        json!({"role":role,"name":name})
    } else {
        json!({"role":role})
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SemanticAction {
    Click,
    Focus,
    Blur,
    SetValue,
    Increment,
    Decrement,
    ScrollIntoView,
    Expand,
    Collapse,
}

impl SemanticAction {
    const ALL: [Self; 9] = [
        Self::Click,
        Self::Focus,
        Self::Blur,
        Self::SetValue,
        Self::Increment,
        Self::Decrement,
        Self::ScrollIntoView,
        Self::Expand,
        Self::Collapse,
    ];

    pub(crate) fn parse(action: &str) -> Result<Self, CliError> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.name() == action)
            .ok_or_else(|| {
                CliError::usage("invalid accessibility action; see hobel inspect --help")
            })
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::Focus => "focus",
            Self::Blur => "blur",
            Self::SetValue => "set_value",
            Self::Increment => "increment",
            Self::Decrement => "decrement",
            Self::ScrollIntoView => "scroll_into_view",
            Self::Expand => "expand",
            Self::Collapse => "collapse",
        }
    }
}

#[derive(Clone, Default, PartialEq)]
pub(crate) struct Key {
    pub name: String,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub logo: bool,
    pub cmd: bool,
    pub repeat: bool,
}

impl Key {
    pub fn validate(&self) -> Result<(), CliError> {
        if self.name.is_empty() || self.name.chars().any(char::is_whitespace) {
            return Err(CliError::usage(
                "expected a key name such as a, enter or left",
            ));
        }
        Ok(())
    }

    fn wire(&self) -> Value {
        let mut request = json!({"version":1,"type":"Input","action":"key","name":self.name});
        for (field, enabled) in [
            ("shift", self.shift),
            ("ctrl", self.ctrl),
            ("alt", self.alt),
            ("logo", self.logo),
            ("cmd", self.cmd),
            ("repeat", self.repeat),
        ] {
            if enabled {
                request[field] = Value::Bool(true);
            }
        }
        request
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct Swipe {
    from: [f64; 2],
    to: [f64; 2],
    steps: u32,
    duration: Duration,
}

impl Swipe {
    pub(crate) fn new(from: [f64; 2], to: [f64; 2]) -> Self {
        Self {
            from,
            to,
            steps: 10,
            duration: Duration::from_millis(250),
        }
    }

    pub(crate) fn configure(&mut self, steps: Option<u32>, duration_ms: Option<u64>) {
        if let Some(steps) = steps {
            self.steps = steps;
        }
        if let Some(duration_ms) = duration_ms {
            self.duration = Duration::from_millis(duration_ms);
        }
    }

    fn run(&self, client: &mut Client<'_>) -> Result<Value, CliError> {
        pointer(client, "down", self.from)?;
        let start = monotonic_now();
        let mut last = self.from;
        let result = (|| {
            for step in 1..=self.steps {
                let at = f64::from(step) / f64::from(self.steps);
                std::thread::sleep(self.duration.mul_f64(at).saturating_sub(start.elapsed()));
                last = if step == self.steps {
                    self.to
                } else {
                    std::array::from_fn(|i| self.from[i] * (1.0 - at) + self.to[i] * at)
                };
                pointer(client, "move", last)?;
            }
            pointer(client, "up", self.to)
        })();
        if result.is_err() {
            let _ = pointer(client, "cancel", last).ok();
        }
        result
    }
}

fn pointer(client: &mut Client<'_>, phase: &str, [x, y]: [f64; 2]) -> Result<Value, CliError> {
    client.request(
        json!({"version":1,"type":"Input","action":"pointer","phase":phase,"x":x,"y":y}),
        "InputResult",
    )
}

pub(crate) fn coordinates<const N: usize>(raw: &str, flag: &str) -> Result<[f64; N], CliError> {
    let error = || {
        CliError::usage(format!(
            "{flag} needs {N} finite comma-separated coordinates"
        ))
    };
    let mut parts = raw.split(',');
    let mut values = [0.0; N];
    for value in &mut values {
        *value = parts
            .next()
            .and_then(|part| part.trim().parse::<f64>().ok())
            .filter(|n| n.is_finite())
            .ok_or_else(error)?;
    }
    if parts.next().is_some() {
        return Err(error());
    }
    Ok(values)
}

pub(crate) fn bounded<T: std::str::FromStr + PartialOrd + std::fmt::Display>(
    raw: &str,
    flag: &str,
    range: RangeInclusive<T>,
) -> Result<T, CliError> {
    raw.parse()
        .ok()
        .filter(|value| range.contains(value))
        .ok_or_else(|| {
            CliError::usage(format!(
                "{flag} must be between {} and {}",
                range.start(),
                range.end()
            ))
        })
}
