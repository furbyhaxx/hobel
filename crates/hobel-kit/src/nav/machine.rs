//! Pure navigation state machine (`NavStack<R>`, `TabNav<T, R>`, `RoutePath`).
//!
//! Uses [`hobel::machine::Effects`] so route transitions (push, pop, pop-to-root, replace, reset,
//! tab switch) are deterministic, testable without a UI runtime, and assign monotonic unique entry
//! IDs so pushing the same route variant twice gets distinct element keys.

use hobel::machine::Effects;

/// One entry on a [`NavStack`], pairing a route value with a monotonic unique `id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavEntry<R> {
    /// Monotonic unique identifier for this stack slot (even when two entries hold equal `R`).
    pub id: u64,
    /// The route payload.
    pub route: R,
}

/// Direction of the most recent [`NavStack`] transition, read by [`super::Navigator`] to choose
/// push vs. pop motion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TransitionKind {
    #[default]
    None,
    Push,
    Pop,
    Replace,
}

/// Events accepted by [`NavStack::step`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NavEvent<R> {
    Push(R),
    Pop,
    PopToRoot,
    Replace(R),
    Reset(R),
}

/// Effects returned by [`NavStack::step`] describing the route change that occurred.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NavEffect<R> {
    /// A route was pushed onto the stack.
    Pushed { id: u64 },
    /// One or more routes were popped from the stack; carries the topmost popped route.
    Popped { route: R },
    /// The top route was replaced in place with a fresh entry id.
    Replaced { id: u64 },
    /// The stack was reset to a single new root route.
    Reset { id: u64 },
    /// The active route changed; Web routers can sync the URL path from `current()`.
    RouteChanged,
}

/// A non-empty navigation stack with monotonic entry IDs and explicit transition direction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavStack<R> {
    entries: Vec<NavEntry<R>>,
    next_id: u64,
    last_transition: TransitionKind,
}

impl<R> NavStack<R> {
    /// Creates a new stack containing only `root` (depth 1).
    pub fn new(root: R) -> Self {
        Self {
            entries: vec![NavEntry { id: 1, route: root }],
            next_id: 2,
            last_transition: TransitionKind::None,
        }
    }

    /// Advances the navigation state machine by one [`NavEvent`], returning [`Effects`].
    pub fn step(&mut self, event: NavEvent<R>) -> Effects<NavEffect<R>> {
        let mut effects = Effects::none();
        match event {
            NavEvent::Push(route) => {
                let id = self.alloc_id();
                self.entries.push(NavEntry { id, route });
                self.last_transition = TransitionKind::Push;
                effects.push(NavEffect::Pushed { id });
                effects.push(NavEffect::RouteChanged);
            }
            NavEvent::Pop => {
                if self.entries.len() > 1
                    && let Some(popped) = self.entries.pop()
                {
                    self.last_transition = TransitionKind::Pop;
                    effects.push(NavEffect::Popped { route: popped.route });
                    effects.push(NavEffect::RouteChanged);
                }
            }
            NavEvent::PopToRoot => {
                if self.entries.len() > 1 {
                    let top = self.entries.pop().expect("len > 1");
                    self.entries.truncate(1);
                    self.last_transition = TransitionKind::Pop;
                    effects.push(NavEffect::Popped { route: top.route });
                    effects.push(NavEffect::RouteChanged);
                }
            }
            NavEvent::Replace(route) => {
                let id = self.alloc_id();
                if let Some(last) = self.entries.last_mut() {
                    *last = NavEntry { id, route };
                } else {
                    self.entries.push(NavEntry { id, route });
                }
                self.last_transition = TransitionKind::Replace;
                effects.push(NavEffect::Replaced { id });
                effects.push(NavEffect::RouteChanged);
            }
            NavEvent::Reset(root) => {
                let id = self.alloc_id();
                self.entries.clear();
                self.entries.push(NavEntry { id, route: root });
                self.last_transition = TransitionKind::Replace;
                effects.push(NavEffect::Reset { id });
                effects.push(NavEffect::RouteChanged);
            }
        }
        effects
    }

    /// Pushes `route` onto the top of the stack and returns its unique entry ID.
    pub fn push(&mut self, route: R) -> u64 {
        let effects = self.step(NavEvent::Push(route));
        for eff in effects {
            if let NavEffect::Pushed { id } = eff {
                return id;
            }
        }
        self.current_entry().id
    }

    /// Pops the top route when `depth() > 1`, returning it; returns `None` at the root.
    pub fn pop(&mut self) -> Option<R> {
        let effects = self.step(NavEvent::Pop);
        for eff in effects {
            if let NavEffect::Popped { route } = eff {
                return Some(route);
            }
        }
        None
    }

    /// Pops all routes above the root. Returns `true` when at least one route was popped.
    pub fn pop_to_root(&mut self) -> bool {
        !self.step(NavEvent::PopToRoot).is_empty()
    }

    /// Replaces the current top route with `route` (with a fresh unique entry ID).
    pub fn replace(&mut self, route: R) -> u64 {
        let effects = self.step(NavEvent::Replace(route));
        for eff in effects {
            if let NavEffect::Replaced { id } = eff {
                return id;
            }
        }
        self.current_entry().id
    }

    /// Clears the stack and sets `root` as the single entry (depth 1).
    pub fn reset(&mut self, root: R) -> u64 {
        let effects = self.step(NavEvent::Reset(root));
        for eff in effects {
            if let NavEffect::Reset { id } = eff {
                return id;
            }
        }
        self.current_entry().id
    }

    /// Whether the stack has at least one pushed route above the root (`depth() > 1`).
    #[inline]
    pub fn can_pop(&self) -> bool {
        self.entries.len() > 1
    }

    /// Number of entries currently on the stack (always `>= 1`).
    #[inline]
    pub fn depth(&self) -> usize {
        self.entries.len()
    }

    /// Reference to the active (top) route.
    #[inline]
    pub fn current(&self) -> &R {
        &self.current_entry().route
    }

    /// Mutable reference to the active (top) route.
    #[inline]
    pub fn current_mut(&mut self) -> &mut R {
        &mut self.entries.last_mut().expect("NavStack is never empty").route
    }

    /// Reference to the active (top) [`NavEntry`].
    #[inline]
    pub fn current_entry(&self) -> &NavEntry<R> {
        self.entries.last().expect("NavStack is never empty")
    }

    /// Reference to the entry directly beneath the top entry, if `can_pop()`.
    #[inline]
    pub fn previous_entry(&self) -> Option<&NavEntry<R>> {
        let len = self.entries.len();
        (len >= 2).then(|| &self.entries[len - 2])
    }

    /// Reference to the root entry (index 0).
    #[inline]
    pub fn root(&self) -> &R {
        &self.entries[0].route
    }

    /// All entries from root (`[0]`) to active top (`[depth() - 1]`).
    #[inline]
    pub fn entries(&self) -> &[NavEntry<R>] {
        &self.entries
    }

    /// Direction of the most recent transition.
    #[inline]
    pub fn last_transition(&self) -> TransitionKind {
        self.last_transition
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }
}

/// Optional URL path codec for binding a [`NavStack`] to `App::same_tab_router` on Web.
///
/// ```
/// use hobel_kit::{NavStack, RoutePath};
///
/// #[derive(Clone, Debug, PartialEq, Eq)]
/// enum Route { Home, Item(u32) }
///
/// impl RoutePath for Route {
///     fn to_path(&self) -> String {
///         match self {
///             Self::Home => "/".into(),
///             Self::Item(id) => format!("/items/{id}"),
///         }
///     }
///     fn from_path(path: &str) -> Option<Self> {
///         if path == "/" { return Some(Self::Home); }
///         path.strip_prefix("/items/")?.parse().ok().map(Self::Item)
///     }
/// }
///
/// let mut nav = NavStack::new(Route::Home);
/// assert!(nav.apply_path("/items/42"));
/// assert_eq!(nav.current_path(), "/items/42");
/// ```
pub trait RoutePath: Sized {
    /// Serializes this route to a URL path (for example `"/books/42"`).
    fn to_path(&self) -> String;
    /// Parses a URL path into a route, returning `None` for unrecognized paths so
    /// `App::same_tab_router` can fall back to the browser.
    fn from_path(path: &str) -> Option<Self>;
}

impl<R: RoutePath + PartialEq> NavStack<R> {
    /// Serializes the active route to its URL path.
    pub fn current_path(&self) -> String {
        self.current().to_path()
    }

    /// Parses `path` via [`RoutePath::from_path`] and navigates to it if recognized:
    /// - If it matches the current route, returns `true` without mutating the stack.
    /// - If it matches the root route, pops to root and returns `true`.
    /// - Otherwise pushes the parsed route onto the stack and returns `true`.
    /// - Returns `false` if `path` is unrecognized.
    pub fn apply_path(&mut self, path: &str) -> bool {
        let Some(route) = R::from_path(path) else {
            return false;
        };
        if self.current() == &route {
            return true;
        }
        if self.root() == &route {
            self.pop_to_root();
        } else {
            self.push(route);
        }
        true
    }
}

/// Tab-preserving nested navigation stacks: one independent [`NavStack<R>`] per tab `T`.
///
/// Switching tabs preserves each tab's stack depth and entry IDs (so scroll positions and
/// mounted state remain keyed per tab); selecting the already-active tab can optionally
/// `pop_to_root()` via [`TabNav::select_or_pop_to_root`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabNav<T, R> {
    active_tab: T,
    tabs: Vec<(T, NavStack<R>)>,
}

/// Events accepted by [`TabNav::step`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabNavEvent<T, R> {
    SelectTab { tab: T, pop_to_root_if_active: bool },
    Active(NavEvent<R>),
}

/// Effects returned by [`TabNav::step`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabNavEffect<T, R> {
    TabSwitched { from: T, to: T },
    Nav(NavEffect<R>),
}

impl<T: Clone + PartialEq, R> TabNav<T, R> {
    /// Builds a [`TabNav`] from `(tab, root_route)` pairs, selecting `active_tab`.
    ///
    /// # Panics
    /// Panics if `tabs` is empty or does not contain `active_tab`.
    pub fn new(active_tab: T, tabs: impl IntoIterator<Item = (T, R)>) -> Self {
        let tabs: Vec<(T, NavStack<R>)> = tabs
            .into_iter()
            .map(|(tab, root)| (tab, NavStack::new(root)))
            .collect();
        assert!(!tabs.is_empty(), "TabNav requires at least one tab");
        assert!(
            tabs.iter().any(|(t, _)| t == &active_tab),
            "TabNav active_tab must exist in tabs"
        );
        Self { active_tab, tabs }
    }

    /// Advances the tab navigator state machine by one [`TabNavEvent`].
    pub fn step(&mut self, event: TabNavEvent<T, R>) -> Effects<TabNavEffect<T, R>> {
        let mut effects = Effects::none();
        match event {
            TabNavEvent::SelectTab { tab, pop_to_root_if_active } => {
                if tab == self.active_tab {
                    if pop_to_root_if_active {
                        for eff in self.active_stack_mut().step(NavEvent::PopToRoot) {
                            effects.push(TabNavEffect::Nav(eff));
                        }
                    }
                } else if self.tabs.iter().any(|(t, _)| t == &tab) {
                    let from = std::mem::replace(&mut self.active_tab, tab.clone());
                    effects.push(TabNavEffect::TabSwitched { from, to: tab });
                }
            }
            TabNavEvent::Active(nav_ev) => {
                for eff in self.active_stack_mut().step(nav_ev) {
                    effects.push(TabNavEffect::Nav(eff));
                }
            }
        }
        effects
    }

    /// Currently active tab identifier.
    #[inline]
    pub fn active_tab(&self) -> &T {
        &self.active_tab
    }

    pub(crate) fn tabs(&self) -> &[(T, NavStack<R>)] {
        &self.tabs
    }

    /// Active tab's [`NavStack`].
    #[inline]
    pub fn active_stack(&self) -> &NavStack<R> {
        self.stack(&self.active_tab)
            .expect("active_tab always exists in TabNav")
    }

    /// Mutable reference to the active tab's [`NavStack`].
    #[inline]
    pub fn active_stack_mut(&mut self) -> &mut NavStack<R> {
        let active = self.active_tab.clone();
        self.stack_mut(&active)
            .expect("active_tab always exists in TabNav")
    }

    /// Looks up the [`NavStack`] for `tab`.
    pub fn stack(&self, tab: &T) -> Option<&NavStack<R>> {
        self.tabs.iter().find(|(t, _)| t == tab).map(|(_, s)| s)
    }

    /// Looks up a mutable [`NavStack`] for `tab`.
    pub fn stack_mut(&mut self, tab: &T) -> Option<&mut NavStack<R>> {
        self.tabs.iter_mut().find(|(t, _)| t == tab).map(|(_, s)| s)
    }

    /// Switches to `tab`, preserving both the old and new tabs' stacks.
    /// Returns `true` if the active tab changed.
    pub fn select(&mut self, tab: T) -> bool {
        !self
            .step(TabNavEvent::SelectTab { tab, pop_to_root_if_active: false })
            .is_empty()
    }

    /// Switches to `tab`, or pops the active tab's stack to root when `tab` is already active.
    /// Returns `true` if either the active tab changed or routes were popped.
    pub fn select_or_pop_to_root(&mut self, tab: T) -> bool {
        !self
            .step(TabNavEvent::SelectTab { tab, pop_to_root_if_active: true })
            .is_empty()
    }

    /// Pushes `route` onto the active tab's stack.
    pub fn push(&mut self, route: R) -> u64 {
        self.active_stack_mut().push(route)
    }

    /// Pops from the active tab's stack when `can_pop()`.
    pub fn pop(&mut self) -> Option<R> {
        self.active_stack_mut().pop()
    }

    /// Pops the active tab's stack to its root.
    pub fn pop_to_root(&mut self) -> bool {
        self.active_stack_mut().pop_to_root()
    }

    /// Whether the active tab's stack can pop (`depth() > 1`).
    #[inline]
    pub fn can_pop(&self) -> bool {
        self.active_stack().can_pop()
    }

    /// Reference to the active route in the active tab.
    #[inline]
    pub fn current(&self) -> &R {
        self.active_stack().current()
    }
}
