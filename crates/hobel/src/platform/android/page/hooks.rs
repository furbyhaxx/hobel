//! URL subscriptions and window notifications tied to a page's lifetime.

use std::sync::Arc;

use crate::app::{AppHandle, Shared};
use crate::open_url::incoming::{Inbox, Listening, OnOpenUrl};
#[cfg(target_os = "android")]
use crate::share::incoming as share;

use super::TypedPage;

/// Whether a page's turn is inside its app's `App::turn_scope` now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Turn {
    #[default]
    Between,
    Within,
}

pub(super) struct PageLinks<S> {
    hook: Option<OnOpenUrl<S>>,
    listener: Option<Listening>,
    #[cfg(target_os = "android")]
    share_listener: Option<share::Listening>,
}

impl<S: 'static> PageLinks<S> {
    pub(super) fn new(hook: Option<OnOpenUrl<S>>) -> Self {
        Self {
            hook,
            listener: None,
            #[cfg(target_os = "android")]
            share_listener: None,
        }
    }

    pub(super) fn listen(&mut self, inbox: &'static Inbox, shared: &Arc<Shared<S>>) {
        if self.listener.is_none()
            && let Some(hook) = self.hook
        {
            self.listener = inbox.listen_page(hook, AppHandle { shared: Arc::clone(shared) });
        }
        #[cfg(target_os = "android")]
        if self.share_listener.is_none() {
            let hook = *crate::sync::lock_unpoisoned(&shared.on_receive_share);
            if let Some(hook) = hook {
                self.share_listener = Some(share::INBOX.listen(hook, AppHandle { shared: Arc::clone(shared) }));
            }
        }
    }
}

impl<S: 'static> TypedPage<S> {
    pub(super) fn notify_released(&mut self) {
        self.links.listener = None;
        #[cfg(target_os = "android")]
        { self.links.share_listener = None; }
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

    /// Runs `f` inside `App::turn_scope` when the page has a live runtime and scope, nesting
    /// re-entrant calls inside the outer turn without double-entering.
    pub(super) fn in_turn<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        if self.turn != Turn::Between || self.rt.is_none() || self.turn_scope.is_none() {
            return f(self);
        }
        self.enter_turn();
        self.turn = Turn::Within;
        let out = f(self);
        self.leave_turn();
        self.turn = Turn::Between;
        out
    }

    fn enter_turn(&mut self) {
        let Some(scope) = self.turn_scope else { return };
        let Some(rt) = &mut self.rt else { return };
        if rt.core().panic_recovery_enabled() {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                rt.with_state_mut(|state| (scope.enter)(state));
            }));
            if let Err(payload) = res {
                let mut payload = Some(payload);
                rt.with_driver(&mut |core, driver| {
                    if let Some(payload) = payload.take() {
                        core.handle_caught_panic(driver, crate::PanicPhase::Update, payload);
                    }
                });
            }
        } else {
            rt.with_state_mut(|state| (scope.enter)(state));
        }
    }

    fn leave_turn(&mut self) {
        let Some(scope) = self.turn_scope else { return };
        let Some(rt) = &mut self.rt else { return };
        if rt.core().panic_recovery_enabled() {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                rt.with_state_mut(|state| (scope.leave)(state));
            }));
            if let Err(payload) = res {
                let mut payload = Some(payload);
                rt.with_driver(&mut |core, driver| {
                    if let Some(payload) = payload.take() {
                        core.handle_caught_panic(driver, crate::PanicPhase::Update, payload);
                    }
                });
            }
        } else {
            rt.with_state_mut(|state| (scope.leave)(state));
        }
    }
}
