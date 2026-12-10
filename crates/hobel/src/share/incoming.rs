use std::sync::{Arc, Mutex};

use crate::{sync::lock_unpoisoned, AppHandle, Tx};

use super::SharedContent;

pub(crate) type OnReceiveShare<S> = fn(&mut S, SharedContent, &mut Tx);

type Sink = Arc<dyn Fn(SharedContent) + Send + Sync>;

enum State {
    Launch(Vec<SharedContent>),
    Listening(Vec<(u64, Sink)>),
    Closed,
}

pub(crate) struct Inbox(Mutex<(State, u64)>);

#[cfg(target_os = "android")]
pub(crate) static INBOX: Inbox = Inbox::new();

impl Inbox {
    const fn new() -> Self {
        Self(Mutex::new((State::Launch(Vec::new()), 0)))
    }

    pub(crate) fn begin_launch(&self) {
        let mut state = lock_unpoisoned(&self.0);
        if matches!(&state.0, State::Closed)
            || matches!(&state.0, State::Listening(v) if v.is_empty())
        {
            state.0 = State::Launch(Vec::new());
        }
    }

    pub(crate) fn settle(&self) {
        let mut state = lock_unpoisoned(&self.0);
        if matches!(state.0, State::Launch(_)) {
            state.0 = State::Closed;
        }
    }

    pub(crate) fn listen<S: 'static>(
        &'static self,
        hook: OnReceiveShare<S>,
        handle: AppHandle<S>,
    ) -> Listening {
        let sink: Sink = Arc::new(move |content| handle.update(move |s, tx| hook(s, content, tx)));
        let mut state = lock_unpoisoned(&self.0);
        state.1 += 1;
        let id = state.1;
        let (mut listeners, kept) = match std::mem::replace(&mut state.0, State::Closed) {
            State::Launch(kept) => (Vec::new(), kept),
            State::Listening(listeners) => (listeners, Vec::new()),
            State::Closed => (Vec::new(), Vec::new()),
        };
        listeners.push((id, Arc::clone(&sink)));
        state.0 = State::Listening(listeners);
        drop(state);
        for item in kept {
            sink(item);
        }
        Listening(self, id)
    }

    pub(crate) fn receive(&self, content: SharedContent) {
        let sink = match &mut lock_unpoisoned(&self.0).0 {
            State::Launch(kept) => {
                kept.push(content);
                return;
            }
            State::Listening(listeners) => listeners.first().map(|(_, sink)| Arc::clone(sink)),
            State::Closed => None,
        };
        if let Some(sink) = sink {
            sink(content);
        }
    }
}

pub(crate) struct Listening(&'static Inbox, u64);

impl Drop for Listening {
    fn drop(&mut self) {
        if let State::Listening(listeners) = &mut lock_unpoisoned(&self.0 .0).0 {
            listeners.retain(|(id, _)| *id != self.1);
        }
    }
}

#[cfg(test)]
#[path = "incoming_tests.rs"]
mod tests;
