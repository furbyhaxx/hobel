//! Modal workspace navigation for compact touch layouts.

mod state;
mod view;

#[cfg(test)]
mod drawer_tests;

pub use state::{NavigationDrawerState, RouteTapPolicy};
pub use view::{NavigationDrawer, NavigationDrawerItem};
