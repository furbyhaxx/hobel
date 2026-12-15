use std::collections::BTreeMap;
use std::hash::Hash;
use std::mem;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::HashMap;
use crate::machine::{Attempt, Effects, Seq};

/// A cooperative cancellation flag shared by a cache entry and its fetcher.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// Creates an uncancelled token.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks all clones as cancelled. This does not interrupt a running worker.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Reports whether cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Hard limits for the entries retained by a [`QueryCache`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryLimits {
    /// Maximum number of entries, including in-flight and failed queries. Zero admits no queries.
    pub max_entries: usize,
    /// Maximum sum of caller-reported payload bytes, including stale values.
    pub max_bytes: usize,
}

/// Freshness on access and optional periodic refresh. By default, values stay fresh until invalidated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QueryPolicy {
    /// Time after a successful fetch when an ensure starts revalidation without hiding old data.
    pub stale_after_ms: Option<u64>,
    /// Time after a fetch settles to refresh a subscribed query. Zero is treated as one millisecond.
    pub refresh_interval_ms: Option<u64>,
}

/// A successful query retained by the cache.
#[derive(Debug)]
pub struct CachedValue<V> {
    /// Fetched data.
    pub data: V,
    /// Caller-reported memory cost of the fetched data.
    pub bytes: usize,
    /// Clock time when the result was accepted.
    pub fetched_at_ms: u64,
    /// Current freshness duration for the value, if set.
    pub stale_after_ms: Option<u64>,
    /// Current periodic refresh interval for the query, if set.
    pub refresh_interval_ms: Option<u64>,
}

/// The state of a query. An absent key has no stored state.
#[derive(Debug)]
pub enum EntryState<V, E> {
    /// No request started yet.
    Idle,
    /// Waiting for the identified fetch; the previous value remains readable during revalidation.
    Loading {
        /// The only attempt whose completion can settle this entry.
        attempt: Attempt,
        /// Shared cooperative cancellation flag.
        cancel: CancelToken,
        /// Clock time when the fetch started.
        started_at_ms: u64,
        /// Last successful value, if any.
        stale: Option<CachedValue<V>>,
    },
    /// The last fetch succeeded.
    Ready {
        /// Current cached value.
        value: CachedValue<V>,
    },
    /// The last fetch failed; the previous value remains readable.
    Error {
        /// Error reported by the fetcher.
        error: E,
        /// Clock time when the error was accepted.
        failed_at_ms: u64,
        /// Last successful value, if any.
        stale: Option<CachedValue<V>>,
    },
}

impl<V, E> EntryState<V, E> {
    /// Returns the latest successful value, including during a refresh or after a failure.
    pub fn value(&self) -> Option<&CachedValue<V>> {
        match self {
            Self::Idle => None,
            Self::Loading { stale, .. } | Self::Error { stale, .. } => stale.as_ref(),
            Self::Ready { value } => Some(value),
        }
    }

    fn take_value(&mut self) -> Option<CachedValue<V>> {
        match mem::replace(self, Self::Idle) {
            Self::Idle => None,
            Self::Loading { stale, .. } | Self::Error { stale, .. } => stale,
            Self::Ready { value } => Some(value),
        }
    }
}

/// A fetch result: the data, its accounted byte size, and its invalidation tags, or an error.
pub type QueryResult<V, E> = Result<(V, usize, Vec<String>), E>;

/// Input to the query cache reducer.
#[derive(Debug)]
pub enum QueryEvent<K, V, E> {
    /// Read or fetch a query and set its policy and subscription for subsequent clock polls.
    Ensure {
        /// Cache key.
        key: K,
        /// Freshness and refresh settings, replacing the previous settings for this key.
        policy: QueryPolicy,
        /// Whether this query is currently used and can refresh on the clock.
        subscribed: bool,
    },
    /// Deliver an attempted fetch's result. An obsolete or cancelled attempt changes nothing.
    Resolve {
        /// Cache key.
        key: K,
        /// Token supplied by the fetch effect.
        attempt: Attempt,
        /// Fetch outcome.
        result: QueryResult<V, E>,
    },
    /// Remove the key and cancel its attempt. Ensure it again to fetch fresh data.
    InvalidateKey(K),
    /// Remove all entries tagged by their last successful fetch, including stale ones.
    InvalidateTag(String),
    /// Pause clock-driven refreshes while hidden and re-arm the next wake when shown.
    SetWindowVisible(bool),
    /// Revalidate due subscribed entries if visible, and report the next refresh deadline.
    PollClock,
}

/// Work requested by the query cache reducer.
#[derive(Debug)]
pub enum QueryEffect<K> {
    /// Start a fetch, then feed its outcome back as a [`QueryEvent::Resolve`].
    Fetch {
        /// Cache key to fetch.
        key: K,
        /// Token to return with the result.
        attempt: Attempt,
        /// Flag for aborting or skipping obsolete work.
        cancel: CancelToken,
    },
    /// The next refresh deadline in milliseconds on the reducer's clock.
    WakeAt(u64),
}

/// An app-owned cache for deduplicated fetches and stale-while-revalidate reads.
///
/// Entry and byte limits apply even while fetching. A result larger than the whole byte budget
/// drops its entry (including any stale value) without evicting other keys. Bytes are the sum of
/// the sizes reported by fetchers, not the size of the cache's own keys, errors, and tag metadata.
/// Eviction is least-recently-used; ensures, mutable reads, fetch starts, and accepted results
/// count as uses. Read with [`Self::state`] to inspect a query without changing that order.
///
/// The cache neither starts work nor reads a clock. Pass the same monotonic clock (in milliseconds)
/// to each event and carry out the returned effects. Only subscribed queries with a refresh interval
/// can schedule a wake. Errors keep any stale value and retry on the next ensure or refresh interval.
pub struct QueryCache<K, V, E> {
    limits: QueryLimits,
    entries: HashMap<K, Entry<V, E>>,
    lru: BTreeMap<u64, K>,
    refresh: BTreeMap<Deadline, K>,
    bytes: usize,
    access: u64,
    attempts: Seq,
    visible: bool,
}

type Deadline = (u64, Attempt);

struct Entry<V, E> {
    state: EntryState<V, E>,
    policy: QueryPolicy,
    subscribed: bool,
    tags: Vec<String>,
    access: u64,
    settled: Option<(Attempt, CancelToken)>,
}

impl<V, E> Entry<V, E> {
    fn bytes(&self) -> usize {
        self.state.value().map_or(0, |value| value.bytes)
    }

    fn active(&self, attempt: Attempt) -> bool {
        matches!(&self.state, EntryState::Loading { attempt: current, cancel, .. }
            if *current == attempt && !cancel.is_cancelled())
    }

    fn cancel(&self) {
        if let EntryState::Loading { cancel, .. } = &self.state {
            cancel.cancel();
        }
        if let Some((_, cancel)) = &self.settled {
            cancel.cancel();
        }
    }

    fn deadline(&self) -> Option<Deadline> {
        if !self.subscribed {
            return None;
        }
        let (attempt, _) = self.settled.as_ref()?;
        let interval = self.policy.refresh_interval_ms?.max(1);
        let since = match &self.state {
            EntryState::Ready { value } => value.fetched_at_ms,
            EntryState::Error { failed_at_ms, .. } => *failed_at_ms,
            _ => return None,
        };
        Some((since.checked_add(interval)?, *attempt))
    }

    fn set_policy(&mut self, policy: QueryPolicy, subscribed: bool) {
        self.policy = policy;
        self.subscribed = subscribed;
        let value = match &mut self.state {
            EntryState::Idle => None,
            EntryState::Loading { stale, .. } | EntryState::Error { stale, .. } => stale.as_mut(),
            EntryState::Ready { value } => Some(value),
        };
        if let Some(value) = value {
            value.stale_after_ms = policy.stale_after_ms;
            value.refresh_interval_ms = policy.refresh_interval_ms;
        }
    }

    fn needs_fetch(&self, now_ms: u64) -> bool {
        match &self.state {
            EntryState::Idle | EntryState::Error { .. } => true,
            EntryState::Loading { cancel, .. } => cancel.is_cancelled(),
            EntryState::Ready { value } => value
                .stale_after_ms
                .is_some_and(|age| now_ms >= value.fetched_at_ms.saturating_add(age)),
        }
    }

    fn start<K>(&mut self, key: K, attempt: Attempt, now_ms: u64) -> QueryEffect<K> {
        if let Some((_, cancel)) = self.settled.take() {
            cancel.cancel();
        }
        let cancel = CancelToken::new();
        self.state = EntryState::Loading {
            attempt,
            cancel: cancel.clone(),
            started_at_ms: now_ms,
            stale: self.state.take_value(),
        };
        QueryEffect::Fetch {
            key,
            attempt,
            cancel,
        }
    }
}

impl<K: Clone + Eq + Hash, V, E> QueryCache<K, V, E> {
    /// Creates an empty cache. The window starts visible.
    pub fn new(limits: QueryLimits) -> Self {
        Self {
            limits,
            entries: HashMap::default(),
            lru: BTreeMap::new(),
            refresh: BTreeMap::new(),
            bytes: 0,
            access: 0,
            attempts: Seq::default(),
            visible: true,
        }
    }

    /// Inspects an entry without changing its eviction order.
    pub fn state(&self, key: &K) -> Option<&EntryState<V, E>> {
        self.entries.get(key).map(|entry| &entry.state)
    }

    /// Reads an entry and marks it most recently used.
    pub fn get(&mut self, key: &K) -> Option<&EntryState<V, E>> {
        let entry = self.entries.get_mut(key)?;
        Self::touch(&mut self.lru, &mut self.access, entry);
        Some(&entry.state)
    }

    /// Checks whether a completion would still be accepted for this key and attempt.
    pub fn is_current(&self, key: &K, attempt: Attempt) -> bool {
        self.entries
            .get(key)
            .is_some_and(|entry| entry.active(attempt))
    }

    /// Returns the number of stored entries, including in-flight queries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Reports whether the cache retains no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the total accounted payload bytes retained by the cache.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Removes an entry, cancelling its fetch token, and returns its last state.
    pub fn remove(&mut self, key: &K) -> Option<EntryState<V, E>> {
        let entry = self.entries.remove(key)?;
        self.lru.remove(&entry.access);
        Self::forget(&entry, &mut self.bytes, &mut self.refresh);
        Some(entry.state)
    }

    /// Cancels all fetch tokens and drops all entries and their tags.
    pub fn clear(&mut self) {
        self.cancel_all();
        self.entries.clear();
        self.lru.clear();
        self.refresh.clear();
        self.bytes = 0;
    }

    /// Applies one event and returns the requested fetches and at most one wake.
    pub fn step(&mut self, event: QueryEvent<K, V, E>, now_ms: u64) -> Effects<QueryEffect<K>> {
        let mut effects = match event {
            QueryEvent::Ensure {
                key,
                policy,
                subscribed,
            } => self.ensure(key, policy, subscribed, now_ms),
            QueryEvent::Resolve {
                key,
                attempt,
                result,
            } => {
                if !self.resolve(&key, attempt, result, now_ms) {
                    return Effects::none();
                }
                Effects::none()
            }
            QueryEvent::InvalidateKey(key) => {
                self.remove(&key);
                return Effects::none();
            }
            QueryEvent::InvalidateTag(tag) => {
                self.entries.retain(|_, entry| {
                    if !entry.tags.contains(&tag) {
                        return true;
                    }
                    self.lru.remove(&entry.access);
                    Self::forget(entry, &mut self.bytes, &mut self.refresh);
                    false
                });
                return Effects::none();
            }
            QueryEvent::SetWindowVisible(visible) => {
                if mem::replace(&mut self.visible, visible) == visible {
                    return Effects::none();
                }
                Effects::none()
            }
            QueryEvent::PollClock => self.poll(now_ms),
        };
        if self.visible
            && let Some((&(due_ms, _), _)) = self.refresh.first_key_value()
        {
            effects.push(QueryEffect::WakeAt(due_ms));
        }
        effects
    }

    fn ensure(
        &mut self,
        key: K,
        policy: QueryPolicy,
        subscribed: bool,
        now_ms: u64,
    ) -> Effects<QueryEffect<K>> {
        if let Some(entry) = self.entries.get_mut(&key) {
            let old_deadline = entry.deadline();
            Self::touch(&mut self.lru, &mut self.access, entry);
            entry.set_policy(policy, subscribed);
            if entry.needs_fetch(now_ms) {
                if let Some(deadline) = old_deadline {
                    self.refresh.remove(&deadline);
                }
                return Effects::one(entry.start(key, self.attempts.next(), now_ms));
            }
            let new_deadline = entry.deadline();
            if old_deadline != new_deadline {
                if let Some(deadline) = old_deadline {
                    self.refresh.remove(&deadline);
                }
                if let Some(deadline) = new_deadline {
                    self.refresh.insert(deadline, key);
                }
            }
            return Effects::none();
        }
        if self.limits.max_entries == 0 {
            return Effects::none();
        }
        if self.entries.len() == self.limits.max_entries {
            self.evict_lru();
        }
        self.access += 1;
        self.lru.insert(self.access, key.clone());
        let mut entry = Entry {
            state: EntryState::Idle,
            policy,
            subscribed,
            tags: Vec::new(),
            access: self.access,
            settled: None,
        };
        let fetch = entry.start(key.clone(), self.attempts.next(), now_ms);
        self.entries.insert(key, entry);
        Effects::one(fetch)
    }

    fn resolve(
        &mut self,
        key: &K,
        attempt: Attempt,
        result: QueryResult<V, E>,
        now_ms: u64,
    ) -> bool {
        let Some(entry) = self.entries.get_mut(key) else {
            return false;
        };
        let EntryState::Loading {
            attempt: current,
            cancel,
            ..
        } = &entry.state
        else {
            return false;
        };
        if *current != attempt || cancel.is_cancelled() {
            return false;
        }
        if let Ok((_, bytes, _)) = &result
            && *bytes > self.limits.max_bytes
        {
            self.remove(key);
            return true;
        }
        entry.settled = Some((attempt, cancel.clone()));
        Self::touch(&mut self.lru, &mut self.access, entry);
        let added = match result {
            Ok((data, bytes, tags)) => {
                self.bytes -= entry.bytes();
                entry.tags = tags;
                entry.state = EntryState::Ready {
                    value: CachedValue {
                        data,
                        bytes,
                        fetched_at_ms: now_ms,
                        stale_after_ms: entry.policy.stale_after_ms,
                        refresh_interval_ms: entry.policy.refresh_interval_ms,
                    },
                };
                bytes
            }
            Err(error) => {
                entry.state = EntryState::Error {
                    error,
                    failed_at_ms: now_ms,
                    stale: entry.state.take_value(),
                };
                0
            }
        };
        if let Some(deadline) = entry.deadline() {
            self.refresh.insert(deadline, key.clone());
        }
        // The result fits by itself and is most recent. Make room before adding to avoid overflow.
        while self.bytes > self.limits.max_bytes - added {
            self.evict_lru();
        }
        self.bytes += added;
        true
    }

    fn poll(&mut self, now_ms: u64) -> Effects<QueryEffect<K>> {
        let mut effects = Effects::none();
        if self.visible {
            while let Some((&(due_ms, _), _)) = self.refresh.first_key_value()
                && due_ms <= now_ms
                && let Some((_, key)) = self.refresh.pop_first()
            {
                if let Some(entry) = self.entries.get_mut(&key) {
                    Self::touch(&mut self.lru, &mut self.access, entry);
                    effects.push(entry.start(key, self.attempts.next(), now_ms));
                }
            }
        }
        effects
    }

    fn touch(lru: &mut BTreeMap<u64, K>, clock: &mut u64, entry: &mut Entry<V, E>) {
        if entry.access != *clock
            && let Some(key) = lru.remove(&entry.access)
        {
            *clock += 1;
            entry.access = *clock;
            lru.insert(*clock, key);
        }
    }

    fn evict_lru(&mut self) {
        if let Some((_, key)) = self.lru.pop_first()
            && let Some(entry) = self.entries.remove(&key)
        {
            Self::forget(&entry, &mut self.bytes, &mut self.refresh);
        }
    }

    fn forget(entry: &Entry<V, E>, bytes: &mut usize, refresh: &mut BTreeMap<Deadline, K>) {
        entry.cancel();
        *bytes -= entry.bytes();
        if let Some(deadline) = entry.deadline() {
            refresh.remove(&deadline);
        }
    }
}

impl<K, V, E> QueryCache<K, V, E> {
    fn cancel_all(&self) {
        for entry in self.entries.values() {
            entry.cancel();
        }
    }
}

impl<K, V, E> Drop for QueryCache<K, V, E> {
    fn drop(&mut self) {
        self.cancel_all();
    }
}
