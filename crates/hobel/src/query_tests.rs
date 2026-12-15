use std::time::Duration;

use super::*;
use crate::test::{By, TestApp};
use crate::{App, AppSpec, Cx, El, text};

type Cache = QueryCache<&'static str, &'static str, io::Error>;

const KEY: &str = "article";

fn cache() -> Cache {
    QueryCache::new(QueryLimits {
        max_entries: 2,
        max_bytes: 64,
    })
}

fn ensure(refresh_interval_ms: Option<u64>) -> QueryEvent<&'static str, &'static str, io::Error> {
    QueryEvent::Ensure {
        key: KEY,
        policy: QueryPolicy {
            refresh_interval_ms,
            ..QueryPolicy::default()
        },
        subscribed: true,
    }
}

fn resolve(
    request: QueryRequest<&'static str>,
    value: &'static str,
) -> QueryEvent<&'static str, &'static str, io::Error> {
    QueryEvent::Resolve {
        key: request.key,
        attempt: request.attempt,
        result: Ok((value, value.len(), Vec::new())),
    }
}

#[test]
fn query_tx_rounds_seconds_to_milliseconds_and_schedules_seconds() {
    let mut cache = cache();
    let mut tx = Tx {
        clock: -0.5,
        ..Tx::default()
    };
    let mut request = None;
    assert!(step(&mut cache, ensure(Some(250)), &mut tx, |fetch| {
        request = Some(fetch)
    }));
    assert!(matches!(
        cache.state(&KEY),
        Some(EntryState::Loading {
            started_at_ms: 0,
            ..
        })
    ));
    assert!(tx.wakes.is_empty());

    let mut tx = Tx {
        clock: 1.2346,
        ..Tx::default()
    };
    let Some(request) = request else {
        panic!("ensure did not dispatch a query");
    };
    step(
        &mut cache,
        resolve(request, "data"),
        &mut tx,
        |_| unreachable!(),
    );
    assert_eq!(
        cache
            .state(&KEY)
            .and_then(EntryState::value)
            .map(|value| value.fetched_at_ms),
        Some(1235)
    );
    assert_eq!(tx.wakes, [Duration::from_secs_f64(1.485 - 1.2346)]);

    let mut hidden = Tx {
        clock: 3.0,
        window_hidden: true,
        ..Tx::default()
    };
    assert!(!step(
        &mut cache,
        QueryEvent::PollClock,
        &mut hidden,
        |_| unreachable!()
    ));
    assert!(hidden.wakes.is_empty());
    assert!(matches!(cache.state(&KEY), Some(EntryState::Ready { .. })));

    let mut shown = Tx {
        clock: 3.001,
        ..Tx::default()
    };
    assert!(poll(&mut cache, &mut shown, |request| assert_eq!(
        request.key,
        KEY
    )));
    assert!(matches!(
        cache.state(&KEY),
        Some(EntryState::Loading {
            started_at_ms: 3001,
            stale: Some(_),
            ..
        })
    ));
    assert!(shown.wakes.is_empty());
}

struct Headless {
    cache: Cache,
    pending: Option<QueryRequest<&'static str>>,
}

fn view(state: &Headless, _: &mut Cx<Headless>) -> El {
    let label = state
        .cache
        .state(&KEY)
        .and_then(EntryState::value)
        .map_or("Fetch", |v| v.data);
    text(label)
        .key("fetch")
        .w(80.0)
        .h(30.0)
        .on_press_tx(|s: &mut Headless, tx| {
            step(&mut s.cache, ensure(None), tx, |request| {
                s.pending = Some(request)
            });
        })
}

#[test]
fn query_test_app_lands_data_and_stays_settled_without_refresh()
-> Result<(), crate::test::SettleTimeout> {
    let spec = AppSpec {
        poll: Some(|state: &mut Headless, _, tx| {
            let changed = if let Some(request) = state.pending.take() {
                step(
                    &mut state.cache,
                    resolve(request, "Loaded"),
                    tx,
                    |_| unreachable!(),
                );
                true
            } else {
                false
            };
            poll(&mut state.cache, tx, |_| unreachable!()) || changed
        }),
        ..AppSpec::new(
            "Queries",
            (100.0, 100.0),
            || Headless {
                cache: cache(),
                pending: None,
            },
            view,
        )
    };
    let mut app = TestApp::from_app(App::new(spec));
    app.click(By::key("fetch"));
    app.pump_and_settle(Duration::from_millis(100))?;
    app.query(By::text("Loaded")).one();
    assert_eq!(app.runtime().wake_deadline(), None);
    assert!(
        !app.tick(),
        "a settled non-refreshing query must not request another frame"
    );
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn query_spawn_delivers_a_fenced_completion() -> Result<(), std::sync::mpsc::RecvTimeoutError> {
    let mut cache = cache();
    let mut tx = Tx::default();
    let (tx_result, rx_result) = std::sync::mpsc::channel();
    step(&mut cache, ensure(None), &mut tx, |request| {
        let tx_result = tx_result.clone();
        request.spawn(
            |key, cancel| {
                assert_eq!(*key, KEY);
                assert!(!cancel.is_cancelled());
                Ok(("worker data", 11, Vec::new()))
            },
            move |event| assert!(tx_result.send(event).is_ok()),
        );
    });
    let result = rx_result.recv_timeout(Duration::from_secs(2))?;
    step(&mut cache, result, &mut tx, |_| unreachable!());
    assert_eq!(
        cache
            .state(&KEY)
            .and_then(EntryState::value)
            .map(|value| value.data),
        Some("worker data")
    );
    assert!(tx.wakes.is_empty());
    Ok(())
}
