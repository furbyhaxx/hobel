//! Native Android home-screen cards. Publishing does not place a widget.
use serde_json::{json, Value};
use std::fmt;

/// A card with a primary action and up to three linked rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    title: String,
    action: String,
    url: String,
    rows: Vec<(String, String)>,
}
impl Card {
    /// Creates a card with a title, primary action label and app URL.
    pub fn new(
        title: impl Into<String>,
        action: impl Into<String>,
        url: impl Into<String>,
    ) -> Self {
        Self {
            title: title.into(),
            action: action.into(),
            url: url.into(),
            rows: Vec::new(),
        }
    }
    /// Adds a linked row. Publication rejects cards with more than three rows.
    pub fn row(mut self, label: impl Into<String>, url: impl Into<String>) -> Self {
        self.rows.push((label.into(), url.into()));
        self
    }
    fn value(&self) -> Result<Value, Error> {
        if self.rows.len() > 3
            || self.title.is_empty()
            || self.action.is_empty()
            || self.url.is_empty()
            || self
                .rows
                .iter()
                .any(|(label, url)| label.is_empty() || url.is_empty())
        {
            return Err(Error::Invalid(
                "card needs a title, action and URLs, and at most three nonempty rows".into(),
            ));
        }
        let value = json!({"title": self.title, "action": self.action, "url": self.url,
            "rows": self.rows.iter().map(|(label, url)| json!({"label":label,"url":url})).collect::<Vec<_>>()});
        if value.to_string().len() > 16 * 1024 {
            return Err(Error::Invalid("card exceeds 16 KiB".into()));
        }
        Ok(value)
    }
}
/// A placed widget and its minimum launcher dimensions in dp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    /// Android app widget ID.
    pub id: i32,
    /// Minimum width in dp, or zero if unknown.
    pub width: i32,
    /// Minimum height in dp, or zero if unknown.
    pub height: i32,
}
/// A pin request was handed to the launcher; placement is not yet confirmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Requested;
/// Why a widget operation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Widgets or pinning are unavailable.
    Unsupported,
    /// The kind, card or instance is invalid.
    Invalid(String),
    /// The widget kind or instance is not present.
    Missing,
    /// The bounded request queue is full.
    Busy,
    /// A newer request replaced this one.
    Superseded,
    /// Android or persistence failed.
    Failed(String),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
fn error(code: &str, message: &str) -> Error {
    match code {
        "Unsupported" => Error::Unsupported,
        "Invalid" => Error::Invalid(message.into()),
        "Missing" => Error::Missing,
        "Busy" => Error::Busy,
        "Superseded" => Error::Superseded,
        _ => Error::Failed(if message.is_empty() {
            code.into()
        } else {
            message.into()
        }),
    }
}
fn request(
    kind: &str,
    op: &str,
    id: Option<i32>,
    card: Option<Card>,
    reply: impl FnOnce(Result<Value, Error>) + Send + 'static,
) {
    if kind.is_empty()
        || kind.len() > 48
        || !kind
            .bytes()
            .enumerate()
            .all(|(i, b)| b.is_ascii_lowercase() || (i > 0 && (b.is_ascii_digit() || b == b'_')))
        || id.is_some_and(|id| id <= 0)
    {
        reply(Err(Error::Invalid(
            "invalid widget kind or instance ID".into(),
        )));
        return;
    }
    let card = match card.map(|card| card.value()).transpose() {
        Ok(card) => card,
        Err(e) => {
            reply(Err(e));
            return;
        }
    };
    let mut request = json!({"op":op, "kind":kind});
    if let Some(id) = id {
        request["id"] = json!(id);
    }
    if let Some(card) = card {
        request["card"] = card;
    }
    crate::android_request::send("widgets", request, move |result| {
        reply(result.map_err(|code| error(&code, "")).and_then(|value| {
            if let Some(code) = value.get("error").and_then(Value::as_str) {
                Err(error(
                    code,
                    value.get("message").and_then(Value::as_str).unwrap_or(""),
                ))
            } else if value.is_object() {
                Ok(value)
            } else {
                Err(Error::Failed("invalid widget response".into()))
            }
        }));
    });
}
/// Publishes the default card for a kind, including future instances.
pub fn publish(kind: &str, card: Card, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    request(kind, "publish", None, Some(card), move |r| {
        reply(r.map(|_| ()))
    });
}
/// Overrides one currently placed instance.
pub fn publish_instance(
    kind: &str,
    id: i32,
    card: Card,
    reply: impl FnOnce(Result<(), Error>) + Send + 'static,
) {
    request(kind, "publish_instance", Some(id), Some(card), move |r| {
        reply(r.map(|_| ()))
    });
}
/// Removes the default and every override, replacing visible cards with the empty state.
pub fn clear(kind: &str, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    request(kind, "clear", None, None, move |r| reply(r.map(|_| ())));
}
/// Removes one override so the instance uses its kind's default.
pub fn clear_instance(kind: &str, id: i32, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    request(kind, "clear_instance", Some(id), None, move |r| {
        reply(r.map(|_| ()))
    });
}
/// Lists currently placed instances and their launcher-reported sizes.
pub fn instances(kind: &str, reply: impl FnOnce(Result<Vec<Instance>, Error>) + Send + 'static) {
    request(kind, "instances", None, None, move |r| {
        reply(r.and_then(|value| {
            value
                .get("instances")
                .and_then(Value::as_array)
                .ok_or_else(|| Error::Failed("invalid instances response".into()))?
                .iter()
                .map(|v| {
                    let number = |key| {
                        v.get(key)
                            .and_then(Value::as_i64)
                            .and_then(|n| i32::try_from(n).ok())
                            .ok_or_else(|| Error::Failed("invalid instance".into()))
                    };
                    Ok(Instance {
                        id: number("id")?,
                        width: number("width")?,
                        height: number("height")?,
                    })
                })
                .collect()
        }))
    });
}
/// Asks the launcher to place a widget. Call only in response to a user gesture.
pub fn request_pin(kind: &str, reply: impl FnOnce(Result<Requested, Error>) + Send + 'static) {
    request(kind, "request_pin", None, None, move |r| {
        reply(r.map(|_| Requested))
    });
}
#[cfg(test)]
#[path = "home_widgets/tests.rs"]
mod tests;
