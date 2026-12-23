//! The player's [`PreviewHost`]: answers go to the dev server (browser), a JSONL file or stdout
//! (desktop), or a custom sink; notifications become the toolbar toast.

use std::cell::RefCell;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::rc::Rc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicU64, Ordering};

use crate::surface::{HostReply, PreviewHost};

/// Callback invoked when a script calls `preview.submit(payload)` in custom Rust players.
pub type SubmitSink = Rc<dyn Fn(serde_json::Value) -> Result<u64, String>>;

#[cfg(not(target_arch = "wasm32"))]
static ANSWER_SEQ: AtomicU64 = AtomicU64::new(1);

pub(crate) struct PlayerHost {
    pub(crate) toast: Rc<RefCell<Option<String>>>,
    pub(crate) submit_sink: Option<SubmitSink>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) answers_path: Option<PathBuf>,
}

impl PreviewHost for PlayerHost {
    fn submit(&self, payload: serde_json::Value, reply: HostReply) {
        if let Some(sink) = &self.submit_sink {
            match sink(payload) {
                Ok(seq) => reply.ok(Some(seq)),
                Err(err) => reply.err(err),
            }
            return;
        }
        #[cfg(target_arch = "wasm32")]
        super::web_bridge::submit_answer(payload, reply);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let target = self.answers_path.clone();
            hobel_script::spawn_blocking(move || {
                match write_native_answer(target.as_deref(), &payload) {
                    Ok(seq) => reply.ok(Some(seq)),
                    Err(err) => reply.err(err.to_string()),
                }
            });
        }
    }

    fn draft(&self, payload: serde_json::Value, reply: HostReply) {
        #[cfg(target_arch = "wasm32")]
        super::web_bridge::post_draft(payload, reply);
        #[cfg(not(target_arch = "wasm32"))]
        {
            drop(payload);
            reply.ok(None);
        }
    }

    fn notify(&self, message: &str) {
        *self.toast.borrow_mut() = Some(message.to_owned());
    }

    fn state(&self) -> Option<String> {
        None
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write_native_answer(
    path: Option<&std::path::Path>,
    payload: &serde_json::Value,
) -> std::io::Result<u64> {
    use std::io::Write;
    let seq = ANSWER_SEQ.fetch_add(1, Ordering::Relaxed);
    let record = serde_json::json!({
        "seq": seq,
        "payload": payload,
    });
    let line = record.to_string();
    if let Some(p) = path {
        if let Some(parent) = p.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)?;
        writeln!(f, "{line}")?;
    } else {
        println!("{line}");
    }
    Ok(seq)
}
