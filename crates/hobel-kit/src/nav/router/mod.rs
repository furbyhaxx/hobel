//! Typed routes and a pure, cursor-based navigation history.

mod codec;
mod state;

pub use super::NavEntry as RouteEntry;
pub use codec::{ParsedUrlPath, RouteCodec, decode_url_component, encode_url_component};
pub use state::{NavDirection, PopGuard, Router, RouterEffect, RouterEvent};

#[cfg(test)]
mod router_tests;
