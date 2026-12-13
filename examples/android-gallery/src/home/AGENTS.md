# Android gallery home demo

- `mod.rs` owns the inline launcher and widget demo; `persistence.rs` serializes background work and `store.rs` validates and atomically writes the private snapshot. `tests.rs` covers routes and account transitions.
- `hub` installs the app handle before `ready`, calls `route` before its generic URL handler, and inserts `view` in its scroll. Never log or display a home URL.
- Links are untrusted: accept only the exact home routes and recheck the current account and session on every open. A pin request is not confirmation.
- Shortcut and widget callbacks return through the hub handle; account changes invalidate old replies. Keep Android publication and widget snapshots in sync with deletion and sign-out.
- Queue early home links until storage loads; corrupt or unreadable storage fails closed. Fresh installs seed synthetic sessions, but an existing signed-out or deleted target must never be recreated implicitly. Android owns pin confirmation; preserve pinned-only targets when recents change.
