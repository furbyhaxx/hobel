/// Whether activating a drawer route also dismisses the drawer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RouteTapPolicy {
    /// Switch an umbrella route and leave its contextual destinations available.
    KeepOpen,
    /// Navigate to a destination and dismiss the drawer.
    #[default]
    CloseDrawer,
}

/// Application-owned visibility for a [`crate::NavigationDrawer`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavigationDrawerState {
    open: bool,
}

impl NavigationDrawerState {
    /// Shows the drawer on the next view commit.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Hides the drawer and returns focus to its opener.
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Returns whether the drawer is open.
    pub const fn is_open(&self) -> bool {
        self.open
    }
}
