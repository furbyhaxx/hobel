//! A bounded, clock-fed cache for cooperative background queries.

#![forbid(unsafe_code)]

mod cache;
#[cfg(test)]
mod cache_tests;

pub use cache::CachedValue;
pub use cache::CancelToken;
pub use cache::EntryState;
pub use cache::QueryCache;
pub use cache::QueryEffect;
pub use cache::QueryEvent;
pub use cache::QueryLimits;
pub use cache::QueryPolicy;
pub use cache::QueryResult;
