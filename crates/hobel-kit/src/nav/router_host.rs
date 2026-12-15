//! Platform history and shared-element bindings for the router reducer.

use std::convert::Infallible;

use hobel::{El, Tx, machine::Effects};

use super::{NavDirection, RouterEffect, RouterEvent};

/// A root-relative location delivered by a history host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryLocation {
    /// Path, including the query and fragment if present.
    pub path: String,
    /// Position in the attached router's history, or `None` for an external location.
    pub index: Option<usize>,
}

impl HistoryLocation {
    /// Converts a host delivery into a reducer event, without duplicating the path string.
    pub fn into_event<R>(self) -> RouterEvent<R> {
        RouterEvent::PopState { path: self.path, index: self.index }
    }
}

/// Browser-like location and history operations. Bind a host to one router initialized at the
/// same location, then apply its effects in order instead of using the router's shortcut methods.
pub trait HistoryHost {
    /// Failure returned by the underlying history implementation.
    type Error;

    /// Reads the currently selected host location.
    fn location(&self) -> Result<HistoryLocation, Self::Error>;

    /// Applies a history effect. UI-only effects leave the host unchanged.
    fn apply(&mut self, effect: &RouterEffect) -> Result<(), Self::Error>;
}

/// An in-memory history host for deterministic headless apps and tests.
#[derive(Clone, Debug)]
pub struct MemoryHistoryHost {
    entries: Vec<HistoryLocation>,
    cursor: usize,
}

impl MemoryHistoryHost {
    /// Creates a host whose only entry is `initial_path`.
    pub fn new(initial_path: impl Into<String>) -> Self {
        Self { entries: vec![HistoryLocation { path: initial_path.into(), index: Some(0) }], cursor: 0 }
    }

    /// Simulates a user selecting another host entry. Returns a single delivery for the app to
    /// pass to the router, or `None` if the position is unavailable or already selected.
    pub fn popstate(&mut self, delta: isize) -> Option<HistoryLocation> {
        let cursor = self.cursor.checked_add_signed(delta)?;
        if cursor == self.cursor {
            return None;
        }
        let location = self.entries.get(cursor)?.clone();
        self.cursor = cursor;
        Some(location)
    }
}

impl HistoryHost for MemoryHistoryHost {
    type Error = Infallible;

    fn location(&self) -> Result<HistoryLocation, Self::Error> {
        Ok(self.entries[self.cursor].clone())
    }

    fn apply(&mut self, effect: &RouterEffect) -> Result<(), Self::Error> {
        match effect {
            RouterEffect::SyncUrl { path, replace: true } => self.entries[self.cursor].path.clone_from(path),
            RouterEffect::SyncUrl { path, replace: false } => {
                self.entries.truncate(self.cursor + 1);
                let index = self.entries[self.cursor].index.map(|i| i + 1);
                self.entries.push(HistoryLocation { path: path.clone(), index });
                self.cursor += 1;
            }
            RouterEffect::TraverseHistory { from, to } => {
                if let Some(cursor) = self.cursor.checked_add(*to).and_then(|cursor| cursor.checked_sub(*from))
                    && cursor < self.entries.len()
                {
                    self.cursor = cursor;
                }
            }
            RouterEffect::AdoptLocation => {
                for entry in &mut self.entries {
                    entry.index = None;
                }
                self.entries[self.cursor].index = Some(0);
            }
            RouterEffect::BlockedByGuard | RouterEffect::Transition { .. } => {}
        }
        Ok(())
    }
}

/// The UI work that remains after applying reducer effects to the host and transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouterOutcome {
    /// No route change or confirmation request; no view commit is needed.
    Unchanged,
    /// Back needs confirmation. The route has not changed.
    BlockedByGuard,
    /// The visible route changed in this direction.
    Navigated(NavDirection),
}

/// Applies route effects in order. Run this in the same transaction that steps the router.
///
/// Pass [`RouterOutcome::Unchanged`] back to an `update_if` handler as `false` to keep it asleep.
/// For a named flight, matched elements draw above clipping ancestors until they land.
pub fn apply_router_effects<H: HistoryHost>(
    host: &mut H,
    tx: &mut Tx,
    effects: Effects<RouterEffect>,
) -> Result<RouterOutcome, H::Error> {
    let mut outcome = RouterOutcome::Unchanged;
    for effect in effects {
        match effect {
            RouterEffect::BlockedByGuard => outcome = RouterOutcome::BlockedByGuard,
            RouterEffect::Transition { direction, flight_group } => {
                if flight_group.is_some() {
                    tx.unclipped_flights();
                }
                outcome = RouterOutcome::Navigated(direction);
            }
            effect => host.apply(&effect)?,
        }
    }
    Ok(outcome)
}

/// Marks the same shared element on both routes, in the group passed to `Router::step_with_flight`.
/// Use distinct names for distinct elements inside that group.
pub fn flight_element(el: El, group: &str, name: &str) -> El {
    el.matched(format!("route-flight/{}:{group}{name}", group.len()))
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};

    use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};
    use web_sys::{History, PopStateEvent, Window};

    use super::{HistoryHost, HistoryLocation, RouterEffect};
    use crate::nav::ParsedUrlPath;

    const POPSTATE: &str = "popstate";
    const STATE_PREFIX: &str = "route-history:";

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = Math, js_name = random)]
        fn random() -> f64;
    }

    /// Owns the browser History API binding and its `popstate` listener until dropped.
    /// The binding owns the active entry's `history.state`; install only one per document.
    pub struct WebHistoryHost {
        window: Window,
        state: Rc<RefCell<WebState>>,
        listener: Closure<dyn FnMut(PopStateEvent)>,
    }

    impl WebHistoryHost {
        /// Binds the current browser location as position zero. Read [`HistoryHost::location`]
        /// to initialize the typed router. Feed listener deliveries into the router as `PopState`
        /// (for example through `AppHandle::update_if`); do not turn them into Push or Replace.
        /// The listener also reports browser errors from commands queued behind a traversal.
        pub fn new(mut deliver: impl FnMut(Result<HistoryLocation, JsValue>) + 'static) -> Result<Self, JsValue> {
            let window = web_sys::window().ok_or_else(|| JsValue::from_str("browser window unavailable"))?;
            let mut state = WebState { history: window.history()?, epoch: 0, awaiting: None, queued: VecDeque::new() };
            state.adopt()?;
            let state = Rc::new(RefCell::new(state));
            let callback_state = Rc::clone(&state);
            let callback_window = window.clone();
            let listener = Closure::new(move |event: PopStateEvent| {
                let result = {
                    let mut state = callback_state.borrow_mut();
                    let index = state.index(&event.state());
                    if let Some(expected) = state.awaiting.take() {
                        if index == Some(expected) {
                            match state.flush() {
                                Ok(()) => return,
                                Err(error) => Err(error),
                            }
                        } else {
                            state.queued.clear();
                            read_location(&callback_window, index)
                        }
                    } else {
                        read_location(&callback_window, index)
                    }
                };
                deliver(result);
            });
            window.add_event_listener_with_callback(POPSTATE, listener.as_ref().unchecked_ref())?;
            Ok(Self { window, state, listener })
        }
    }

    impl Drop for WebHistoryHost {
        fn drop(&mut self) {
            let _ = self.window.remove_event_listener_with_callback(POPSTATE, self.listener.as_ref().unchecked_ref());
        }
    }

    impl HistoryHost for WebHistoryHost {
        type Error = JsValue;

        fn location(&self) -> Result<HistoryLocation, Self::Error> {
            let state = self.state.borrow();
            read_location(&self.window, state.index(&state.history.state()?))
        }

        fn apply(&mut self, effect: &RouterEffect) -> Result<(), Self::Error> {
            if matches!(effect, RouterEffect::Transition { .. } | RouterEffect::BlockedByGuard) {
                return Ok(());
            }
            let mut state = self.state.borrow_mut();
            if state.awaiting.is_some() {
                state.queued.push_back(effect.clone());
                return Ok(());
            }
            state.apply(effect)
        }
    }

    struct WebState {
        history: History,
        epoch: u64,
        awaiting: Option<usize>,
        queued: VecDeque<RouterEffect>,
    }

    impl WebState {
        fn marker(&self, index: usize) -> JsValue {
            JsValue::from_str(&format!("{STATE_PREFIX}{}:{index}", self.epoch))
        }

        fn index(&self, marker: &JsValue) -> Option<usize> {
            let marker = marker.as_string()?;
            let (epoch, index) = marker.strip_prefix(STATE_PREFIX)?.split_once(':')?;
            (epoch.parse::<u64>().ok()? == self.epoch).then(|| index.parse().ok()).flatten()
        }

        fn adopt(&mut self) -> Result<(), JsValue> {
            self.epoch = random().to_bits();
            self.history.replace_state_with_url(&self.marker(0), "", None)
        }

        fn apply(&mut self, effect: &RouterEffect) -> Result<(), JsValue> {
            match effect {
                RouterEffect::AdoptLocation => self.adopt(),
                RouterEffect::SyncUrl { path, replace } => {
                    if ParsedUrlPath::parse(path).is_none() {
                        return Err(JsValue::from_str("history URL must be a root-relative path"));
                    }
                    let index = self
                        .index(&self.history.state()?)
                        .ok_or_else(|| JsValue::from_str("current browser entry is not bound to this router"))?;
                    if *replace {
                        self.history.replace_state_with_url(&self.marker(index), "", Some(path))
                    } else {
                        self.history.push_state_with_url(&self.marker(index + 1), "", Some(path))
                    }
                }
                RouterEffect::TraverseHistory { from, to } => {
                    let delta = i32::try_from(from.abs_diff(*to))
                        .map_err(|_| JsValue::from_str("browser history offset exceeds i32"))?;
                    if delta != 0 {
                        self.history.go_with_delta(if to < from { -delta } else { delta })?;
                        self.awaiting = Some(*to);
                    }
                    Ok(())
                }
                RouterEffect::Transition { .. } | RouterEffect::BlockedByGuard => Ok(()),
            }
        }

        fn flush(&mut self) -> Result<(), JsValue> {
            while self.awaiting.is_none()
                && let Some(effect) = self.queued.pop_front()
            {
                if let Err(error) = self.apply(&effect) {
                    self.queued.clear();
                    return Err(error);
                }
            }
            Ok(())
        }
    }

    fn read_location(window: &Window, index: Option<usize>) -> Result<HistoryLocation, JsValue> {
        let location = window.location();
        let mut path = location.pathname()?;
        path.push_str(&location.search()?);
        path.push_str(&location.hash()?);
        Ok(HistoryLocation { path, index })
    }
}

#[cfg(target_arch = "wasm32")]
pub use web::WebHistoryHost;
