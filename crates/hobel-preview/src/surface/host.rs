//! The app hosting a surface, as scripts reach it through `@hobel/preview`.

use std::collections::BTreeMap;

use hobel_script::{Completer, Data};

/// What a surface's scripts can ask of the app that hosts it, through the `@hobel/preview`
/// module (`submit`, `draft`, `notify`, `state`). It is the only host module a surface
/// registers: `require("fs")` and any other module name fail with "module not found".
pub trait PreviewHost {
    /// `await preview.submit(payload)`: the user's answer. Settle `reply` with the answer's
    /// sequence number (or an error) now or later, from any thread.
    fn submit(&self, payload: serde_json::Value, reply: HostReply);
    /// `await preview.draft(payload)`: an unfinished answer worth keeping.
    fn draft(&self, payload: serde_json::Value, reply: HostReply);
    /// `preview.notify(message)`: a short message for the user.
    fn notify(&self, message: &str);
    /// `preview.state()`: the named state the host asks the screen to show (`"empty"`,
    /// `"error"`, ...), `None` for the default.
    fn state(&self) -> Option<String>;
}

/// Settles one `preview.submit` or `preview.draft` call; the script's promise resolves to
/// `{ ok: true, seq? }` or rejects with the message. `Send`, so any thread can settle it.
#[derive(Debug)]
pub struct HostReply {
    done: Completer,
}

impl HostReply {
    pub(crate) fn new(done: Completer) -> Self {
        Self { done }
    }

    /// Resolves the call, with the answer's sequence number when the host numbers answers.
    pub fn ok(self, seq: Option<u64>) {
        let mut obj = BTreeMap::new();
        obj.insert("ok".to_owned(), Data::Bool(true));
        if let Some(seq) = seq {
            obj.insert(
                "seq".to_owned(),
                Data::Integer(i64::try_from(seq).unwrap_or(i64::MAX)),
            );
        }
        self.done.complete(Data::Map(obj));
    }

    /// Rejects the call with `message`.
    pub fn err(self, message: impl Into<String>) {
        self.done.reject(message);
    }
}
