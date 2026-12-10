//! Declarative route stack and navigator (`NavStack`, `TabNav`, `Navigator`, `RoutePath`).

mod machine;
mod view;

pub use machine::{
    NavEffect, NavEntry, NavEvent, NavStack, RoutePath, TabNav, TabNavEffect, TabNavEvent,
    TransitionKind,
};
pub use view::{NavTransition, Navigator};

#[cfg(test)]
#[path = "nav/nav_tests.rs"]
mod tests;
