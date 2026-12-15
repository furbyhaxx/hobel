use hobel::machine::Effects;

use super::{ParsedUrlPath, RouteCodec, RouteEntry};

/// Policy for leaving the current route via Back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopGuard {
    /// Back is allowed if there is an earlier route.
    #[default]
    Allow,
    /// Back is blocked; the caller can ask for confirmation, then allow and retry it.
    ConfirmRequired,
}

/// Direction to use for route motion and shared-element transitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavDirection {
    /// A new or later history entry became active.
    Forward,
    /// An earlier history entry became active.
    Back,
    /// The active history entry was replaced in place.
    Replace,
}

/// An input to the router reducer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouterEvent<R> {
    /// Append a route after the current position, discarding forward history.
    Push(R),
    /// Replace the current entry without discarding forward history.
    Replace(R),
    /// Move back one entry if permitted.
    Back,
    /// Move forward one entry if available.
    Forward,
    /// Return to the first entry if permitted, retaining forward history.
    PopToRoot,
    /// Accept a location already selected by the host. This never pushes a URL.
    PopState {
        /// Root-relative URL path as delivered by the host.
        path: String,
        /// Position in host history, if it belongs to the current routing history.
        index: Option<usize>,
    },
}

/// An action a caller can carry out after reducing a navigation event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouterEffect {
    /// Write a URL to the host history.
    SyncUrl {
        /// Canonical path including any query or fragment.
        path: String,
        /// Replace the current URL instead of appending an entry.
        replace: bool,
    },
    /// Move the host cursor without rewriting URLs. Also restores a guarded browser Back.
    TraverseHistory {
        /// Position the host is moving from.
        from: usize,
        /// Position the host should select.
        to: usize,
    },
    /// Start a fresh routing history at an already-selected, recognized external location.
    AdoptLocation,
    /// The requested backward move needs confirmation.
    BlockedByGuard,
    /// Coordinate route motion in the same commit as the state change.
    Transition {
        /// Direction of the visible route change.
        direction: NavDirection,
        /// Label for the matched elements crossing this transition, if supplied.
        flight_group: Option<String>,
    },
}

/// Non-empty typed navigation history stored in application state.
///
/// Use [`Self::step`] when a host or a view must react to changes. The shortcut methods change
/// only this value and are useful when no platform history is attached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Router<R> {
    entries: Vec<RouteEntry<R>>,
    cursor: usize,
    next_id: u64,
    guard: PopGuard,
    last_direction: Option<NavDirection>,
}

impl<R: RouteCodec> Router<R> {
    /// Starts a history at `root`.
    pub fn new(root: R) -> Self {
        Self {
            entries: vec![RouteEntry { id: 1, route: root }],
            cursor: 0,
            next_id: 2,
            guard: PopGuard::Allow,
            last_direction: None,
        }
    }

    /// Starts a history from a typed deep link, if recognized by the application.
    pub fn from_path(path: &str) -> Option<Self> {
        R::from_path(path).map(Self::new)
    }

    /// Returns the current route.
    pub fn current(&self) -> &R {
        &self.current_entry().route
    }

    /// Returns the current entry, with a key that is stable across history traversal.
    pub fn current_entry(&self) -> &RouteEntry<R> {
        &self.entries[self.cursor]
    }

    /// Returns the earlier entry when it is eligible for a predictive Back preview.
    pub fn previous_entry(&self) -> Option<&RouteEntry<R>> {
        self.can_pop().then(|| &self.entries[self.cursor - 1])
    }

    /// Returns the whole history, including entries reachable by Forward.
    pub fn entries(&self) -> &[RouteEntry<R>] {
        &self.entries
    }

    /// Returns the current index into [`Self::entries`].
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Returns the last direction, or `None` before the first transition.
    pub fn last_direction(&self) -> Option<NavDirection> {
        self.last_direction
    }

    /// Sets the backward navigation policy until the caller changes it again.
    pub fn set_pop_guard(&mut self, guard: PopGuard) {
        self.guard = guard;
    }

    /// Returns the current backward navigation policy.
    pub fn pop_guard(&self) -> PopGuard {
        self.guard
    }

    /// Returns whether an earlier entry exists, regardless of the current guard.
    pub fn can_go_back(&self) -> bool {
        self.cursor > 0
    }

    /// Returns whether a later entry exists.
    pub fn can_go_forward(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    /// Returns whether Back can proceed without confirmation.
    pub fn can_pop(&self) -> bool {
        self.can_go_back() && self.guard == PopGuard::Allow
    }

    /// Formats the current route and returns its percent-encoded path segments, excluding query and fragment.
    pub fn segments(&self) -> Vec<String> {
        ParsedUrlPath::parse(&self.current().to_path())
            .map_or_else(Vec::new, |parts| parts.segments().map(str::to_owned).collect())
    }

    /// Tests a whole-segment prefix against the current route, ignoring its query and fragment.
    /// Supply the prefix segments in percent-encoded form, as in the route's formatted URL.
    pub fn is_active_prefix(&self, prefix: &[&str]) -> bool {
        let path = self.current().to_path();
        let Some(parts) = ParsedUrlPath::parse(&path) else {
            return false;
        };
        let mut segments = parts.segments();
        prefix.iter().all(|&segment| segments.next() == Some(segment))
    }

    /// Pushes a new route and drops any forward history.
    pub fn push(&mut self, route: R) {
        self.entries.truncate(self.cursor + 1);
        let entry = self.new_entry(route);
        self.entries.push(entry);
        self.move_to(self.cursor + 1, NavDirection::Forward);
    }

    /// Replaces the current entry with a new route, retaining forward history.
    pub fn replace(&mut self, route: R) {
        self.entries[self.cursor] = self.new_entry(route);
        self.last_direction = Some(NavDirection::Replace);
    }

    /// Moves back if permitted. Returns whether the active entry changed.
    pub fn back(&mut self) -> bool {
        self.can_pop() && self.move_to(self.cursor - 1, NavDirection::Back)
    }

    /// Moves forward if available. Returns whether the active entry changed.
    pub fn forward(&mut self) -> bool {
        self.can_go_forward() && self.move_to(self.cursor + 1, NavDirection::Forward)
    }

    /// Moves to the first entry if permitted, retaining later entries for Forward.
    pub fn pop_to_root(&mut self) -> bool {
        self.can_pop() && self.move_to(0, NavDirection::Back)
    }

    /// Updates the route and returns the host and transition effects, doing no I/O itself.
    pub fn step(&mut self, event: RouterEvent<R>) -> Effects<RouterEffect> {
        self.step_inner(event, || None)
    }

    /// Like [`Self::step`], with a matching scope for elements animated in this commit.
    pub fn step_with_flight(&mut self, event: RouterEvent<R>, group: impl Into<String>) -> Effects<RouterEffect> {
        self.step_inner(event, || Some(group.into()))
    }

    fn step_inner(
        &mut self,
        event: RouterEvent<R>,
        flight_group: impl FnOnce() -> Option<String>,
    ) -> Effects<RouterEffect> {
        let from = self.cursor;
        let (direction, host_effect) = match event {
            RouterEvent::Push(route) => {
                self.push(route);
                (NavDirection::Forward, Some(self.sync_url(false)))
            }
            RouterEvent::Replace(route) => {
                self.replace(route);
                (NavDirection::Replace, Some(self.sync_url(true)))
            }
            RouterEvent::Back | RouterEvent::PopToRoot if !self.can_go_back() => return Effects::none(),
            RouterEvent::Back | RouterEvent::PopToRoot if !self.can_pop() => {
                return Effects::one(RouterEffect::BlockedByGuard);
            }
            RouterEvent::Back | RouterEvent::PopToRoot => {
                if matches!(event, RouterEvent::Back) {
                    self.back();
                } else {
                    self.pop_to_root();
                }
                (NavDirection::Back, Some(RouterEffect::TraverseHistory { from, to: self.cursor }))
            }
            RouterEvent::Forward => {
                if !self.forward() {
                    return Effects::none();
                }
                (NavDirection::Forward, Some(RouterEffect::TraverseHistory { from, to: self.cursor }))
            }
            RouterEvent::PopState { path, index } => {
                let Some(route) = R::from_path(&path) else {
                    return Effects::none();
                };
                if let Some(to) = index.filter(|&i| self.entries.get(i).is_some_and(|entry| entry.route == route)) {
                    let direction = if to < from {
                        if !self.can_pop() {
                            return Effects::two(
                                RouterEffect::TraverseHistory { from: to, to: from },
                                RouterEffect::BlockedByGuard,
                            );
                        }
                        NavDirection::Back
                    } else if to > from {
                        NavDirection::Forward
                    } else {
                        return Effects::none();
                    };
                    self.move_to(to, direction);
                    (direction, None)
                } else {
                    let entry = self.new_entry(route);
                    self.entries.clear();
                    self.entries.push(entry);
                    self.move_to(0, NavDirection::Replace);
                    (NavDirection::Replace, Some(RouterEffect::AdoptLocation))
                }
            }
        };
        let transition = RouterEffect::Transition { direction, flight_group: flight_group() };
        match host_effect {
            Some(host_effect) => Effects::two(host_effect, transition),
            None => Effects::one(transition),
        }
    }

    fn new_entry(&mut self, route: R) -> RouteEntry<R> {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        RouteEntry { id, route }
    }

    fn move_to(&mut self, cursor: usize, direction: NavDirection) -> bool {
        self.cursor = cursor;
        self.last_direction = Some(direction);
        true
    }

    fn sync_url(&self, replace: bool) -> RouterEffect {
        RouterEffect::SyncUrl { path: self.current().to_path(), replace }
    }
}
