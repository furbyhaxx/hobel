use std::time::Duration;

use hobel::{BackEdge, Cx, El, Tx, machine::Effects, test::TestApp, text};

use super::*;
use crate::nav::{HistoryHost, MemoryHistoryHost, Navigator, RouterOutcome, apply_router_effects};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Route {
    Home,
    Item { name: String, tags: Vec<String>, anchor: Option<String> },
}

impl RouteCodec for Route {
    fn to_path(&self) -> String {
        match self {
            Self::Home => "/".into(),
            Self::Item { name, tags, anchor } => {
                let mut path = format!("/items/{}", encode_url_component(name));
                for (i, tag) in tags.iter().enumerate() {
                    path.push(if i == 0 { '?' } else { '&' });
                    path.push_str("tag=");
                    path.push_str(&encode_url_component(tag));
                }
                if let Some(anchor) = anchor {
                    path.push('#');
                    path.push_str(&encode_url_component(anchor));
                }
                path
            }
        }
    }

    fn from_path(path: &str) -> Option<Self> {
        let parts = ParsedUrlPath::parse(path)?;
        let mut segments = parts.segments();
        match (segments.next(), segments.next(), segments.next()) {
            (None, None, None) => Some(Self::Home),
            (Some("items"), Some(name), None) if !name.is_empty() => {
                let name = decode_url_component(name)?.into_owned();
                let tags = parts
                    .query_pairs()
                    .filter(|(key, _)| *key == "tag")
                    .map(|(_, value)| decode_url_component(value).map(|value| value.into_owned()))
                    .collect::<Option<_>>()?;
                let anchor = match parts.fragment() {
                    Some(anchor) => Some(decode_url_component(anchor)?.into_owned()),
                    None => None,
                };
                Some(Self::Item { name, tags, anchor })
            }
            _ => None,
        }
    }
}

fn item(name: &str) -> Route {
    Route::Item { name: name.into(), tags: Vec::new(), anchor: None }
}

#[test]
fn nested_deep_links_round_trip_delimiters_unicode_and_repeated_query_keys() -> Result<(), &'static str> {
    let path = "/items/tea%2Fcaf%C3%A9?tag=red%26blue&tag=a%2Bb%3Dc#step%20%231";
    let route = Route::Item {
        name: "tea/café".into(),
        tags: vec!["red&blue".into(), "a+b=c".into()],
        anchor: Some("step #1".into()),
    };
    assert_eq!(route.to_path(), path);
    let router = Router::<Route>::from_path(path).ok_or("deep link rejected")?;
    assert_eq!(router.current(), &route);
    assert_eq!(router.segments(), ["items", "tea%2Fcaf%C3%A9"]);
    assert!(router.is_active_prefix(&["items"]));
    assert!(!router.is_active_prefix(&["item"]));
    assert!(!router.is_active_prefix(&["items", "tea"]));
    assert!(Route::from_path("/items/%FF").is_none());
    assert!(Route::from_path("/items/tea?tag=a%2").is_none());
    assert!(Route::from_path("//other.example/items/tea").is_none());
    Ok(())
}

#[test]
fn replacement_preserves_forward_entries_and_push_discards_them() {
    let mut router = Router::new(Route::Home);
    router.push(item("first"));
    let first = router.current_entry().id;
    router.push(item("later"));
    let later = router.current_entry().id;
    assert!(router.back());
    assert_eq!(router.current_entry().id, first);
    router.replace(item("replacement"));
    let replacement = router.current_entry().id;
    assert_ne!(replacement, first);
    assert!(router.forward());
    assert_eq!(router.current_entry().id, later);
    assert!(router.pop_to_root());
    assert_eq!(router.current(), &Route::Home);
    assert!(!router.back());
    assert!(router.forward());
    assert_eq!(router.current_entry().id, replacement);
    router.push(item("branch"));
    assert!(!router.forward());
    assert_eq!(router.entries().len(), 3);
    assert_ne!(router.current_entry().id, later);
}

#[test]
fn guarded_back_keeps_current_entry_and_emits_only_confirmation() {
    let mut router = Router::new(Route::Home);
    assert_eq!(
        router.step_with_flight(RouterEvent::Push(item("detail")), "preview"),
        Effects::two(
            RouterEffect::SyncUrl { path: "/items/detail".into(), replace: false },
            RouterEffect::Transition { direction: NavDirection::Forward, flight_group: Some("preview".into()) },
        ),
    );
    let detail_id = router.current_entry().id;
    router.set_pop_guard(PopGuard::ConfirmRequired);
    assert!(router.can_go_back());
    assert!(!router.can_pop());
    assert!(!router.back());
    assert_eq!(router.step(RouterEvent::PopToRoot), Effects::one(RouterEffect::BlockedByGuard));
    assert_eq!(router.current_entry().id, detail_id);

    router.set_pop_guard(PopGuard::Allow);
    assert!(router.back());
    assert_eq!(router.current(), &Route::Home);
}

#[test]
fn host_popstate_moves_between_duplicate_urls_without_new_entries() -> Result<(), &'static str> {
    let mut router = Router::new(Route::Home);
    let mut host = MemoryHistoryHost::new("/");
    for event in [RouterEvent::Push(item("same")), RouterEvent::Push(item("same"))] {
        for effect in router.step(event) {
            let Ok(()) = host.apply(&effect);
        }
    }
    let last = router.current_entry().id;
    let previous = host.popstate(-1).ok_or("missing browser back")?;
    assert_eq!(previous.path, "/items/same");
    let effects = router.step(previous.into_event());
    assert_eq!(effects, Effects::one(RouterEffect::Transition { direction: NavDirection::Back, flight_group: None }));
    for effect in effects {
        let Ok(()) = host.apply(&effect);
    }
    assert_ne!(router.current_entry().id, last);
    let next = host.popstate(1).ok_or("popstate truncated browser forward history")?;
    assert_eq!(
        router.step(next.into_event()),
        Effects::one(RouterEffect::Transition { direction: NavDirection::Forward, flight_group: None })
    );
    assert_eq!(router.current_entry().id, last);
    assert_eq!(host.popstate(1), None);

    router.set_pop_guard(PopGuard::ConfirmRequired);
    let previous = host.popstate(-1).ok_or("missing guarded browser back")?;
    let effects = router.step(previous.into_event());
    assert_eq!(effects, Effects::two(RouterEffect::TraverseHistory { from: 1, to: 2 }, RouterEffect::BlockedByGuard));
    for effect in effects {
        let Ok(()) = host.apply(&effect);
    }
    let Ok(restored) = host.location();
    assert_eq!(restored.index, Some(2));
    assert!(router.step(restored.into_event()).is_empty());
    assert_eq!(router.current_entry().id, last);
    Ok(())
}

struct Screen {
    router: Router<Route>,
    host: MemoryHistoryHost,
    outcome: RouterOutcome,
}

impl Screen {
    fn dispatch(&mut self, event: RouterEvent<Route>, tx: &mut Tx) {
        let effects = self.router.step(event);
        let Ok(outcome) = apply_router_effects(&mut self.host, tx, effects);
        self.outcome = outcome;
    }
}

fn view(screen: &Screen, cx: &mut Cx<Screen>) -> El {
    Navigator::for_router("nav", &screen.router, |route, _| match route {
        Route::Home => text("Home").key("home"),
        Route::Item { name, .. } => text(name).key("detail"),
    })
    .on_pop_tx(|screen: &mut Screen, tx| screen.dispatch(RouterEvent::Back, tx))
    .build(cx)
}

#[test]
fn predictive_back_cancels_without_popping_then_commits_once_and_goes_idle() {
    let mut screen = Screen {
        router: Router::new(Route::Home),
        host: MemoryHistoryHost::new("/"),
        outcome: RouterOutcome::Unchanged,
    };
    for effect in screen.router.step(RouterEvent::Push(item("Detail"))) {
        let Ok(()) = screen.host.apply(&effect);
    }
    let mut app = TestApp::phone(screen, view);
    assert!(app.find_key("home").is_some(), "the earlier screen should be mounted beneath Detail");

    assert!(app.runtime_mut().set_back_gesture(0.65, BackEdge::Left));
    app.tick();
    assert!(app.runtime_mut().end_back_gesture(false));
    assert!(app.pump_and_settle(Duration::from_secs(2)).is_ok());
    assert_eq!(app.state().router.current(), &item("Detail"));
    let Ok(location) = app.state().host.location();
    assert_eq!(location.path, "/items/Detail");

    assert!(app.runtime_mut().set_back_gesture(0.8, BackEdge::Left));
    app.tick();
    assert!(app.runtime_mut().end_back_gesture(true));
    app.press_back();
    assert_eq!(app.state().router.current(), &Route::Home);
    assert_eq!(app.state().outcome, RouterOutcome::Navigated(NavDirection::Back));
    let Ok(location) = app.state().host.location();
    assert_eq!(location.path, "/");
    assert!(app.pump_and_settle(Duration::from_secs(2)).is_ok());
    assert_eq!((0..30).filter(|_| app.tick()).count(), 0);
    assert_eq!(app.runtime().wake_deadline(), None);
}

#[test]
fn guarded_navigator_does_not_preview_but_can_request_confirmation() {
    let mut screen = Screen {
        router: Router::new(Route::Home),
        host: MemoryHistoryHost::new("/"),
        outcome: RouterOutcome::Unchanged,
    };
    for effect in screen.router.step(RouterEvent::Push(item("Detail"))) {
        let Ok(()) = screen.host.apply(&effect);
    }
    screen.router.set_pop_guard(PopGuard::ConfirmRequired);
    let mut app = TestApp::phone(screen, view);
    assert!(app.find_key("home").is_none());
    app.press_back();
    assert_eq!(app.state().outcome, RouterOutcome::BlockedByGuard);
    assert_eq!(app.state().router.current(), &item("Detail"));
}
