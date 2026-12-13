//! Android launcher actions. Published shortcuts and pinned shortcuts are separate: removing
//! an action from recents does not remove a user's pin.

use serde_json::{Value, json};
use std::{collections::HashSet, fmt};

/// An app-owned launcher action identified independently of its label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    id: String,
    label: String,
    url: String,
    long_label: Option<String>,
    icon: Option<String>,
}

impl Action {
    /// Creates an action with an opaque stable ID, short label and app route.
    pub fn new(id: impl Into<String>, label: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            url: url.into(),
            long_label: None,
            icon: None,
        }
    }

    /// Sets the longer launcher label.
    pub fn long_label(mut self, label: impl Into<String>) -> Self {
        self.long_label = Some(label.into());
        self
    }

    /// Sets an app drawable resource name; otherwise the application icon is used.
    pub fn icon(mut self, name: impl Into<String>) -> Self {
        self.icon = Some(name.into());
        self
    }

    fn validate(&self) -> Result<(), Error> {
        validate_id(&self.id)?;
        if self.label.trim().is_empty()
            || self.url.trim().is_empty()
            || self
                .long_label
                .as_ref()
                .is_some_and(|s| s.trim().is_empty())
            || self.icon.as_ref().is_some_and(|s| {
                s.is_empty()
                    || !s
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            })
        {
            return Err(Error::Invalid(
                "invalid label, route or drawable name".into(),
            ));
        }
        Ok(())
    }

    fn wire(&self) -> Value {
        json!({"id": self.id, "label": self.label, "url": self.url,
            "long_label": self.long_label, "icon": self.icon})
    }
}

/// Actual dynamic entries and requested entries that did not fit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publication {
    /// IDs currently published by Hobel, in manager rank order.
    pub published: Vec<String>,
    /// Requested IDs not currently published.
    pub omitted: Vec<String>,
}

/// Android accepted the request to show a pin prompt, not necessarily the pin itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Requested;

/// A launcher operation did not complete.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// This host does not support the operation.
    Unsupported,
    /// The worker or foreground prompt is busy.
    Busy,
    /// A newer queued publication replaced this request.
    Superseded,
    /// Input or a resource is invalid.
    Invalid(String),
    /// The Android user is locked.
    Locked,
    /// The ID does not exist.
    Missing,
    /// An immutable shortcut conflicts with the request.
    Immutable,
    /// Android throttled a mutation. The contained publication is the actual partial state.
    RateLimited(Publication),
    /// The launcher declined the pin request.
    Refused,
    /// A publication failed after Android may have applied some changes.
    Partial {
        /// The actual manager state after the failure.
        publication: Publication,
        /// The platform failure detail.
        message: String,
    },
    /// A platform or transport failure.
    Failed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}

fn validate_id(id: &str) -> Result<(), Error> {
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
    {
        Err(Error::Invalid("invalid shortcut ID".into()))
    } else {
        Ok(())
    }
}

fn strings(value: &Value, key: &str) -> Result<Vec<String>, Error> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Failed(format!("missing {key}")))?
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_owned)
                .ok_or_else(|| Error::Failed(format!("invalid {key}")))
        })
        .collect()
}

fn publication(value: &Value) -> Result<Publication, Error> {
    Ok(Publication {
        published: strings(value, "published")?,
        omitted: strings(value, "omitted")?,
    })
}

fn response(result: Result<Value, String>) -> Result<Value, Error> {
    let value = result.map_err(|s| error(&s, &Value::Null))?;
    if !value.is_object() || value.get("error").is_some_and(|error| !error.is_string()) {
        return Err(Error::Failed("invalid shortcut response".into()));
    }
    if let Some(code) = value.get("error").and_then(Value::as_str) {
        Err(error(code, &value))
    } else {
        Ok(value)
    }
}

fn error(code: &str, value: &Value) -> Error {
    match code {
        "Unsupported" => Error::Unsupported,
        "Busy" => Error::Busy,
        "Superseded" => Error::Superseded,
        "Invalid" => Error::Invalid(
            value
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("invalid shortcut")
                .into(),
        ),
        "Locked" => Error::Locked,
        "Missing" => Error::Missing,
        "Immutable" => Error::Immutable,
        "RateLimited" => publication(value)
            .map(Error::RateLimited)
            .unwrap_or_else(|e| e),
        "Partial" => publication(value)
            .map(|publication| Error::Partial {
                publication,
                message: value
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("platform failure")
                    .into(),
            })
            .unwrap_or_else(|e| e),
        "Refused" => Error::Refused,
        _ => Error::Failed(
            value
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or(code)
                .into(),
        ),
    }
}

/// Replaces Hobel's ordered dynamic actions, leaving foreign actions and pins untouched.
/// On throttling, the error contains actual state and the latest list is retried on resume.
pub fn publish(
    actions: Vec<Action>,
    reply: impl FnOnce(Result<Publication, Error>) + Send + 'static,
) {
    let mut ids = HashSet::new();
    for action in &actions {
        if let Err(e) = action.validate() {
            reply(Err(e));
            return;
        }
        if !ids.insert(&action.id) {
            reply(Err(Error::Invalid("duplicate shortcut ID".into())));
            return;
        }
    }
    crate::android_request::send(
        "shortcuts",
        json!({"op":"publish", "actions": actions.iter().map(Action::wire).collect::<Vec<_>>()}),
        move |r| reply(response(r).and_then(|v| publication(&v))),
    );
}

/// Updates an existing dynamic or pinned action without adding it to recents.
pub fn update(action: Action, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    if let Err(e) = action.validate() {
        reply(Err(e));
        return;
    }
    unit(json!({"op":"update", "action":action.wire()}), reply);
}

fn unit(request: Value, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    crate::android_request::send("shortcuts", request, move |r| {
        reply(response(r).map(|_| ()))
    });
}

fn by_id(op: &str, id: &str, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    if let Err(e) = validate_id(id) {
        reply(Err(e));
        return;
    }
    unit(json!({"op":op, "id":id}), reply);
}

/// Disables a deleted or unauthorized action, including its pins.
pub fn disable(id: &str, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    by_id("disable", id, reply);
}
/// Re-enables a previously disabled action.
pub fn enable(id: &str, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    by_id("enable", id, reply);
}
/// Reports a successful action to Android's ranking system.
pub fn report_used(id: &str, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    by_id("report_used", id, reply);
}

/// Requests a launcher pin prompt from a foreground user gesture.
pub fn request_pin(id: &str, reply: impl FnOnce(Result<Requested, Error>) + Send + 'static) {
    if let Err(e) = validate_id(id) {
        reply(Err(e));
        return;
    }
    crate::android_request::send(
        "shortcuts",
        json!({"op":"request_pin", "id":id}),
        move |r| reply(response(r).map(|_| Requested)),
    );
}

/// Returns confirmed pinned Hobel IDs, not pending pin requests.
pub fn pinned(reply: impl FnOnce(Result<Vec<String>, Error>) + Send + 'static) {
    crate::android_request::send("shortcuts", json!({"op":"pinned"}), move |r| {
        reply(response(r).and_then(|v| strings(&v, "ids")))
    });
}

#[cfg(test)]
#[path = "app_shortcuts/tests.rs"]
mod tests;
