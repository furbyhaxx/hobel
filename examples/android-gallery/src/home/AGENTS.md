# Android gallery home demo

- `mod.rs` owns the inline launcher and widget demo; `tests.rs` covers its route and account transitions.
- `hub` installs the app handle before `ready`, calls `route` before its generic URL handler, and inserts `view` in its scroll. Never log or display a home URL.
- Links are untrusted: accept only the exact home routes and recheck the current account and session on every open. A pin request is not confirmation.
- Shortcut and widget callbacks return through the hub handle; account changes invalidate old replies. Keep Android publication and widget snapshots in sync with deletion and sign-out.
