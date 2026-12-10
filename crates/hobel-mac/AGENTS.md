# AGENTS.md — hobel-mac

Small macOS-only helper crate for bundled Hobel apps: remembered window frame, fullscreen helpers, quiet relaunch integration with `scripts/mac-app`, and `hobel-notify` convenience wiring.

## Layout
- `src/lib.rs`: window frame persistence, fullscreen, notification helpers.
- `src/quiet.rs`: quiet relaunch handoff paired with `scripts/mac-app`.

## Integration & invariants
- Dependencies: `hobel-notify` (sits beside `hobel`).
- Non-macOS targets must still type-check cleanly via safe stubs/no-ops where exposed cross-platform.
- Cross-update: changing quiet-relaunch env/protocol in `src/quiet.rs` -> update `scripts/mac-app`.
