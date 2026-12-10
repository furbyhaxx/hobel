use super::*;
use hobel::machine::Effects;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Route {
    Home,
    Library,
    Book(u32),
    Player,
}

impl RoutePath for Route {
    fn to_path(&self) -> String {
        match self {
            Self::Home => "/".into(),
            Self::Library => "/library".into(),
            Self::Book(id) => format!("/book/{id}"),
            Self::Player => "/player".into(),
        }
    }

    fn from_path(path: &str) -> Option<Self> {
        match path {
            "/" => Some(Self::Home),
            "/library" => Some(Self::Library),
            "/player" => Some(Self::Player),
            _ => path.strip_prefix("/book/")?.parse().ok().map(Self::Book),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Home,
    Library,
    Search,
}

#[test]
fn nav_stack_push_pop_pop_to_root_replace_reset_and_unique_ids() {
    let mut nav = NavStack::new(Route::Home);
    assert_eq!(nav.depth(), 1);
    assert!(!nav.can_pop());
    assert_eq!(nav.current(), &Route::Home);
    assert_eq!(nav.previous_entry(), None);
    assert_eq!(nav.last_transition(), TransitionKind::None);
    assert_eq!(nav.pop(), None);
    assert!(!nav.pop_to_root());

    // Pushing the same route variant twice yields distinct monotonic IDs.
    let id1 = nav.push(Route::Book(7));
    let id2 = nav.push(Route::Book(7));
    assert_ne!(id1, id2);
    assert_eq!(nav.depth(), 3);
    assert!(nav.can_pop());
    assert_eq!(nav.current_entry().id, id2);
    assert_eq!(nav.previous_entry().unwrap().id, id1);
    assert_eq!(nav.last_transition(), TransitionKind::Push);

    // Pop returns top and updates direction.
    assert_eq!(nav.pop(), Some(Route::Book(7)));
    assert_eq!(nav.depth(), 2);
    assert_eq!(nav.current_entry().id, id1);
    assert_eq!(nav.last_transition(), TransitionKind::Pop);

    // Push deeper then pop_to_root.
    nav.push(Route::Player);
    assert_eq!(nav.depth(), 3);
    assert!(nav.pop_to_root());
    assert_eq!(nav.depth(), 1);
    assert_eq!(nav.current(), &Route::Home);
    assert_eq!(nav.last_transition(), TransitionKind::Pop);

    // Replace swaps top entry in place with a fresh ID.
    let before = nav.current_entry().id;
    let replaced = nav.replace(Route::Library);
    assert_ne!(before, replaced);
    assert_eq!(nav.depth(), 1);
    assert_eq!(nav.current(), &Route::Library);
    assert_eq!(nav.last_transition(), TransitionKind::Replace);

    // Reset clears stack to a single root.
    nav.push(Route::Book(1));
    nav.push(Route::Player);
    let reset_id = nav.reset(Route::Home);
    assert_eq!(nav.depth(), 1);
    assert_eq!(nav.current_entry().id, reset_id);
    assert_eq!(nav.current(), &Route::Home);
}

#[test]
fn nav_stack_step_returns_typed_effects() {
    let mut nav = NavStack::new(Route::Home);
    let eff: Vec<_> = nav.step(NavEvent::Push(Route::Book(9))).into_iter().collect();
    assert_eq!(eff, vec![NavEffect::Pushed { id: 2 }, NavEffect::RouteChanged]);

    let pop: Vec<_> = nav.step(NavEvent::Pop).into_iter().collect();
    assert_eq!(pop, vec![NavEffect::Popped { route: Route::Book(9) }, NavEffect::RouteChanged]);

    // Popping at root produces no effects.
    let noop: Effects<NavEffect<Route>> = nav.step(NavEvent::Pop);
    assert!(noop.is_empty());
}

#[test]
fn tab_nav_preserves_independent_stacks_and_supports_reselect_pop_to_root() {
    let mut tabs =
        TabNav::new(Tab::Home, [(Tab::Home, Route::Home), (Tab::Library, Route::Library), (Tab::Search, Route::Home)]);

    assert_eq!(tabs.active_tab(), &Tab::Home);
    tabs.push(Route::Book(1));
    tabs.push(Route::Player);
    assert_eq!(tabs.active_stack().depth(), 3);

    // Switch to Library and push a different route.
    assert!(tabs.select(Tab::Library));
    assert_eq!(tabs.active_tab(), &Tab::Library);
    assert_eq!(tabs.active_stack().depth(), 1);
    tabs.push(Route::Book(42));
    assert_eq!(tabs.current(), &Route::Book(42));

    // Switch back to Home: its 3-deep stack is preserved intact.
    assert!(tabs.select(Tab::Home));
    assert_eq!(tabs.active_stack().depth(), 3);
    assert_eq!(tabs.current(), &Route::Player);

    // Re-selecting already-active tab with select_or_pop_to_root pops to root.
    assert!(tabs.select_or_pop_to_root(Tab::Home));
    assert_eq!(tabs.active_stack().depth(), 1);
    assert_eq!(tabs.current(), &Route::Home);
    // Calling again at root is a no-op.
    assert!(!tabs.select_or_pop_to_root(Tab::Home));

    // Library tab still holds its pushed route.
    assert_eq!(tabs.stack(&Tab::Library).unwrap().current(), &Route::Book(42));
}

#[test]
fn route_path_round_trip_and_apply_path() {
    let mut nav = NavStack::new(Route::Home);
    assert_eq!(nav.current_path(), "/");

    assert!(nav.apply_path("/book/99"));
    assert_eq!(nav.current(), &Route::Book(99));
    assert_eq!(nav.current_path(), "/book/99");
    assert_eq!(nav.depth(), 2);

    // Re-applying current path is a no-op returning true.
    assert!(nav.apply_path("/book/99"));
    assert_eq!(nav.depth(), 2);

    // Unrecognized path returns false without changing the stack.
    assert!(!nav.apply_path("/unknown/route"));
    assert_eq!(nav.current(), &Route::Book(99));

    // Applying root path pops back to root.
    assert!(nav.apply_path("/"));
    assert_eq!(nav.depth(), 1);
    assert_eq!(nav.current(), &Route::Home);
}
