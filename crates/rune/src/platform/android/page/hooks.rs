//! URL subscriptions and window notifications tied to a page's lifetime.

use std::sync::Arc;

use crate::app::{AppHandle, Shared};
use crate::open_url::incoming::{Inbox, Listening, OnOpenUrl};

use super::TypedPage;

pub(super) struct PageLinks<S> {
    hook: Option<OnOpenUrl<S>>,
    listener: Option<Listening>,
}

impl<S: 'static> PageLinks<S> {
    pub(super) fn new(hook: Option<OnOpenUrl<S>>) -> Self {
        Self { hook, listener: None }
    }

    pub(super) fn listen(&mut self, inbox: &'static Inbox, shared: &Arc<Shared<S>>) {
        if self.listener.is_none()
            && let Some(hook) = self.hook
        {
            self.listener = inbox.listen_page(hook, AppHandle { shared: Arc::clone(shared) });
        }
    }
}

impl<S: 'static> TypedPage<S> {
    pub(super) fn notify_released(&mut self) {
        self.links.listener = None;
        if self.announced {
            self.announced = false;
            if let Some(on_released) = self.on_window_released.as_mut() {
                on_released(&self.handle);
            }
        }
    }

    pub(super) fn notify_ready_after_draw(&mut self) {
        if !self.ready_notified {
            self.ready_notified = true;
            self.handle.set_ready(true);
            if let Some(on_ready) = self.on_ready.as_mut() {
                on_ready(&self.handle);
            }
        }
    }
}
