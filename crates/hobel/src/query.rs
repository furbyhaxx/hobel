//! Run a [`QueryCache`] from handlers and an app's poll hook without a background timer at rest.
//!
//! Keep the cache in app state. Feed it [`QueryEvent::Ensure`] from the handler that needs the
//! data (or from `App::on_ready` for startup work), and call [`poll`] from `AppSpec::poll`.
//! Send completed fetches back to [`step`] on the UI thread, for example via `AppHandle::update`.

#![forbid(unsafe_code)]

use std::hash::Hash;
use std::io;

use hobel_core::machine::Attempt;

use crate::Tx;

pub use hobel_core::query::CachedValue;
pub use hobel_core::query::CancelToken;
pub use hobel_core::query::EntryState;
pub use hobel_core::query::QueryCache;
pub use hobel_core::query::QueryEffect;
pub use hobel_core::query::QueryEvent;
pub use hobel_core::query::QueryLimits;
pub use hobel_core::query::QueryPolicy;
pub use hobel_core::query::QueryResult;

/// A pending fetch dispatched by the transaction adapter. Tests can complete it directly;
/// apps can run it on Hobel's shared task workers with [`Self::spawn`].
pub struct QueryRequest<K> {
    /// The key to load.
    pub key: K,
    /// The fencing token to send back in [`QueryEvent::Resolve`].
    pub attempt: Attempt,
    /// The cooperative flag to check during work.
    pub cancel: CancelToken,
}

impl<K: Clone + Send + 'static> QueryRequest<K> {
    /// Loads the query on a task worker (a separate task on the web). `deliver` should post
    /// the result to the UI thread; it is also called on the dispatching thread if spawning fails.
    /// A request cancelled before the work starts or finishes delivers nothing.
    pub fn spawn<V, E>(
        self,
        load: impl FnOnce(&K, &CancelToken) -> QueryResult<V, E> + Send + 'static,
        deliver: impl FnOnce(QueryEvent<K, V, E>) + Clone + Send + 'static,
    ) where
        E: From<io::Error>,
    {
        if self.cancel.is_cancelled() {
            return;
        }
        let Self {
            key,
            attempt,
            cancel,
        } = self;
        let worker_key = key.clone();
        let worker_deliver = deliver.clone();
        let task = hobel_core::task::spawn("query", move || {
            if cancel.is_cancelled() {
                return;
            }
            let result = load(&worker_key, &cancel);
            if !cancel.is_cancelled() {
                worker_deliver(QueryEvent::Resolve {
                    key: worker_key,
                    attempt,
                    result,
                });
            }
        });
        if let Err(error) = task {
            deliver(QueryEvent::Resolve {
                key,
                attempt,
                result: Err(error.into()),
            });
        }
    }
}

/// Applies a query event using the transaction clock and dispatches any fetch requests.
///
/// The dispatcher may spawn the request or drive it deterministically in a test. Returns whether
/// a fetch started, not whether every possible event changed the cache. Clock polls synchronize
/// the cache with the transaction's visibility before refreshing.
pub fn step<K: Clone + Eq + Hash, V, E>(
    cache: &mut QueryCache<K, V, E>,
    event: QueryEvent<K, V, E>,
    tx: &mut Tx,
    mut fetch: impl FnMut(QueryRequest<K>),
) -> bool {
    let now_ms = (tx.clock().max(0.0) * 1000.0).round() as u64;
    let visible = tx.window_visible();
    if matches!(event, QueryEvent::PollClock) {
        // PollClock will schedule the next wake after consuming any overdue deadlines.
        cache.step(QueryEvent::SetWindowVisible(visible), now_ms);
    }
    let mut started = false;
    for effect in cache.step(event, now_ms) {
        match effect {
            QueryEffect::Fetch {
                key,
                attempt,
                cancel,
            } => {
                fetch(QueryRequest {
                    key,
                    attempt,
                    cancel,
                });
                started = true;
            }
            QueryEffect::WakeAt(due_ms) if visible => tx.wake_at(due_ms as f64 / 1000.0),
            QueryEffect::WakeAt(_) => {}
        }
    }
    started
}

/// Refreshes due queries. Pass the result on from `AppSpec::poll`: it is true only when a query
/// entered loading. Hobel calls poll on visibility changes, separately from refresh deadlines.
pub fn poll<K: Clone + Eq + Hash, V, E>(
    cache: &mut QueryCache<K, V, E>,
    tx: &mut Tx,
    fetch: impl FnMut(QueryRequest<K>),
) -> bool {
    step(cache, QueryEvent::PollClock, tx, fetch)
}

#[cfg(test)]
#[path = "query_tests.rs"]
mod tests;
