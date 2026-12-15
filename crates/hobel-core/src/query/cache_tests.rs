use super::*;
use crate::machine::{Attempt, Effects};

type Cache = QueryCache<&'static str, &'static str, &'static str>;

fn cache(max_entries: usize, max_bytes: usize) -> Cache {
    Cache::new(QueryLimits {
        max_entries,
        max_bytes,
    })
}

fn ensure(
    key: &'static str,
    stale_after_ms: Option<u64>,
    refresh_interval_ms: Option<u64>,
    subscribed: bool,
) -> QueryEvent<&'static str, &'static str, &'static str> {
    QueryEvent::Ensure {
        key,
        policy: QueryPolicy {
            stale_after_ms,
            refresh_interval_ms,
        },
        subscribed,
    }
}

fn fetch(effects: Effects<QueryEffect<&str>>) -> (Attempt, CancelToken) {
    let Effects::One(QueryEffect::Fetch {
        attempt, cancel, ..
    }) = effects
    else {
        panic!("expected one fetch, got {effects:?}");
    };
    (attempt, cancel)
}

fn resolve(
    cache: &mut Cache,
    key: &'static str,
    attempt: Attempt,
    data: &'static str,
    bytes: usize,
    now: u64,
) -> Effects<QueryEffect<&'static str>> {
    cache.step(
        QueryEvent::Resolve {
            key,
            attempt,
            result: Ok((data, bytes, vec![data.to_owned()])),
        },
        now,
    )
}

#[test]
fn deduplicates_loads_and_revalidates_stale_values_at_the_boundary() {
    let mut cache = cache(4, 100);
    let request = || ensure("article", Some(20), None, true);
    let (attempt, _) = fetch(cache.step(request(), 5));
    assert!(cache.step(request(), 7).is_empty());
    assert!(resolve(&mut cache, "article", attempt, "first", 10, 9).is_empty());
    assert!(cache.step(request(), 28).is_empty());
    let (refresh, _) = fetch(cache.step(request(), 29));
    assert!(matches!(cache.state(&"article"), Some(EntryState::Loading {
        attempt, started_at_ms: 29, stale: Some(value), ..
    }) if *attempt == refresh && value.data == "first" && value.bytes == 10));
    assert_eq!(cache.bytes(), 10);
    assert!(cache.step(request(), 33).is_empty());
    assert!(resolve(&mut cache, "article", refresh, "second", 5, 40).is_empty());
    assert_eq!(cache.bytes(), 5);
    assert_eq!(
        cache
            .state(&"article")
            .and_then(EntryState::value)
            .map(|value| value.data),
        Some("second")
    );
    assert!(cache.step(QueryEvent::PollClock, 100).is_empty());
}

#[test]
fn invalidation_and_cancellation_fence_off_late_results() {
    let mut cache = cache(1, 10);
    let (first, cancelled) = fetch(cache.step(ensure("a", None, None, true), 0));
    cache.step(QueryEvent::InvalidateKey("a"), 1);
    assert!(cancelled.is_cancelled());
    let (second, current) = fetch(cache.step(ensure("a", None, None, true), 1));
    assert!(resolve(&mut cache, "a", first, "late", 1, 2).is_empty());
    assert!(cache.is_current(&"a", second));
    current.cancel();
    assert!(resolve(&mut cache, "a", second, "cancelled", 1, 3).is_empty());
    let (third, _) = fetch(cache.step(ensure("a", None, None, true), 3));
    assert!(resolve(&mut cache, "a", third, "current", 1, 4).is_empty());
    assert_eq!(
        cache
            .state(&"a")
            .and_then(EntryState::value)
            .map(|value| value.data),
        Some("current")
    );
}

#[test]
fn byte_and_entry_limits_evict_by_recency_and_cancel_tokens() {
    let mut cache = cache(3, 10);
    let (a, a_cancel) = fetch(cache.step(ensure("a", None, None, true), 0));
    resolve(&mut cache, "a", a, "shared", 5, 1);
    let (b, b_cancel) = fetch(cache.step(ensure("b", None, None, true), 2));
    resolve(&mut cache, "b", b, "shared", 5, 3);
    let (c, c_cancel) = fetch(cache.step(ensure("c", None, None, true), 4));
    assert!(cache.get(&"a").is_some());
    resolve(&mut cache, "c", c, "c", 5, 5);
    assert!(b_cancel.is_cancelled());
    assert!(cache.state(&"b").is_none());
    assert!(!a_cancel.is_cancelled());
    assert_eq!((cache.len(), cache.bytes()), (2, 10));

    let (d, d_cancel) = fetch(cache.step(ensure("d", None, None, true), 6));
    assert!(cache.get(&"a").is_some());
    fetch(cache.step(ensure("e", None, None, true), 7));
    assert!(c_cancel.is_cancelled());
    assert_eq!((cache.len(), cache.bytes()), (3, 5));
    fetch(cache.step(ensure("f", None, None, true), 8));
    assert!(d_cancel.is_cancelled());
    assert!(resolve(&mut cache, "d", d, "late", 2, 9).is_empty());

    cache.step(QueryEvent::InvalidateTag("shared".to_owned()), 10);
    assert!(a_cancel.is_cancelled());
    assert_eq!((cache.len(), cache.bytes()), (2, 0));
}

#[test]
fn oversize_refresh_drops_its_entry_without_flushing_other_values() {
    let mut cache = cache(3, 10);
    let (a, _) = fetch(cache.step(ensure("a", Some(1), None, true), 0));
    resolve(&mut cache, "a", a, "a", 5, 1);
    let (b, b_cancel) = fetch(cache.step(ensure("b", None, None, true), 2));
    resolve(&mut cache, "b", b, "b", 5, 3);
    let (refresh, cancel) = fetch(cache.step(ensure("a", Some(1), None, true), 4));
    assert!(resolve(&mut cache, "a", refresh, "large", 11, 5).is_empty());
    assert!(cancel.is_cancelled());
    assert!(!b_cancel.is_cancelled());
    assert!(cache.state(&"a").is_none());
    assert_eq!((cache.len(), cache.bytes()), (1, 5));
}

#[test]
fn byte_limit_comparison_cannot_overflow() {
    let mut cache = cache(2, usize::MAX);
    let (a, a_cancel) = fetch(cache.step(ensure("a", None, None, true), 0));
    resolve(&mut cache, "a", a, "a", usize::MAX, 1);
    let (b, _) = fetch(cache.step(ensure("b", None, None, true), 1));
    resolve(&mut cache, "b", b, "b", 1, 2);
    assert!(a_cancel.is_cancelled());
    assert_eq!((cache.len(), cache.bytes()), (1, 1));
}

#[test]
fn refresh_pauses_when_hidden_and_resumes_only_for_subscribed_queries() {
    let mut cache = cache(3, 100);
    let (a, _) = fetch(cache.step(ensure("a", None, Some(20), true), 0));
    let (b, _) = fetch(cache.step(ensure("b", None, Some(5), false), 0));
    assert!(matches!(
        resolve(&mut cache, "a", a, "a", 10, 1),
        Effects::One(QueryEffect::WakeAt(21))
    ));
    assert!(matches!(
        resolve(&mut cache, "b", b, "b", 10, 1),
        Effects::One(QueryEffect::WakeAt(21))
    ));
    assert!(
        cache
            .step(QueryEvent::SetWindowVisible(false), 6)
            .is_empty()
    );
    assert!(cache.step(QueryEvent::PollClock, 30).is_empty());
    assert_eq!(
        cache
            .state(&"a")
            .and_then(EntryState::value)
            .map(|value| value.fetched_at_ms),
        Some(1)
    );
    assert!(matches!(
        cache.step(QueryEvent::SetWindowVisible(true), 30),
        Effects::One(QueryEffect::WakeAt(21))
    ));
    assert!(matches!(
        cache.step(QueryEvent::PollClock, 30),
        Effects::One(QueryEffect::Fetch { key: "a", .. })
    ));
    assert!(cache.step(QueryEvent::PollClock, 31).is_empty());
}

#[test]
fn failed_refresh_retains_data_and_tags_and_retries_after_interval() {
    let mut cache = cache(2, 10);
    let (a, _) = fetch(cache.step(ensure("a", None, Some(10), true), 0));
    resolve(&mut cache, "a", a, "tag", 5, 1);
    let (refresh, _) = fetch(cache.step(QueryEvent::PollClock, 11));
    let error = cache.step(
        QueryEvent::Resolve {
            key: "a",
            attempt: refresh,
            result: Err("offline"),
        },
        12,
    );
    assert!(matches!(error, Effects::One(QueryEffect::WakeAt(22))));
    assert!(matches!(cache.state(&"a"), Some(EntryState::Error {
        error: "offline", failed_at_ms: 12, stale: Some(value)
    }) if value.data == "tag"));
    assert_eq!(cache.bytes(), 5);
    assert!(matches!(
        cache.step(QueryEvent::PollClock, 21),
        Effects::One(QueryEffect::WakeAt(22))
    ));
    let (retry, cancelled) = fetch(cache.step(QueryEvent::PollClock, 22));
    cache.step(QueryEvent::InvalidateTag("tag".to_owned()), 23);
    assert!(cancelled.is_cancelled());
    assert!(resolve(&mut cache, "a", retry, "late", 3, 23).is_empty());
    assert_eq!(cache.bytes(), 0);
    assert!(cache.step(QueryEvent::PollClock, 100).is_empty());
}

#[test]
fn unsubscribing_removes_a_previously_scheduled_refresh() {
    let mut cache = cache(1, 10);
    let (a, _) = fetch(cache.step(ensure("a", None, Some(5), true), 0));
    resolve(&mut cache, "a", a, "a", 5, 1);
    assert!(cache.step(ensure("a", None, Some(5), false), 2).is_empty());
    assert!(cache.step(QueryEvent::PollClock, 6).is_empty());
    assert!(matches!(
        cache.step(ensure("a", None, Some(10), true), 8),
        Effects::One(QueryEffect::WakeAt(11))
    ));
    assert!(matches!(
        cache.step(QueryEvent::PollClock, 9),
        Effects::One(QueryEffect::WakeAt(11))
    ));
}

#[test]
fn removal_clear_and_drop_cancel_work_and_discard_deadlines() {
    let mut cache = cache(3, 10);
    let (a, a_cancel) = fetch(cache.step(ensure("a", None, Some(20), true), 0));
    resolve(&mut cache, "a", a, "a", 5, 1);
    let (_, b_cancel) = if let Effects::Two(
        QueryEffect::Fetch {
            attempt, cancel, ..
        },
        QueryEffect::WakeAt(21),
    ) = cache.step(ensure("b", None, Some(20), true), 2)
    {
        (attempt, cancel)
    } else {
        panic!("expected b to start without losing a's deadline");
    };
    assert!(matches!(cache.remove(&"a"), Some(EntryState::Ready { .. })));
    assert!(a_cancel.is_cancelled());
    cache.clear();
    assert!(b_cancel.is_cancelled());
    assert!(cache.is_empty());
    assert!(cache.step(QueryEvent::PollClock, 30).is_empty());
    let (_, c_cancel) = fetch(cache.step(ensure("c", None, Some(20), true), 31));
    drop(cache);
    assert!(c_cancel.is_cancelled());
}
