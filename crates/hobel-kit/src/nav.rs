//! Declarative navigators, typed routes, and platform history bindings.

mod machine;
mod router;
mod router_host;
mod view;

pub use machine::{
    NavEffect, NavEntry, NavEvent, NavStack, RoutePath, TabNav, TabNavEffect, TabNavEvent, TransitionKind,
};
pub use router::{
    NavDirection, ParsedUrlPath, PopGuard, RouteCodec, RouteEntry, Router, RouterEffect, RouterEvent,
    decode_url_component, encode_url_component,
};
#[cfg(target_arch = "wasm32")]
pub use router_host::WebHistoryHost;
pub use router_host::{
    HistoryHost, HistoryLocation, MemoryHistoryHost, RouterOutcome, apply_router_effects, flight_element,
};
pub use view::{NavTransition, Navigator};

#[cfg(test)]
#[path = "nav/nav_tests.rs"]
mod tests;
