# AGENTS.md — rune-mac

Small macOS-only helper crate for bundled Rune apps: remembered window frame, fullscreen helpers, quiet relaunch integration with `scripts/mac-app`, and `rune-notify` convenience wiring.

## Layout
- `src/lib.rs`: window frame persistence, fullscreen, notification helpers.
- `src/quiet.rs`: quiet relaunch handoff paired with `scripts/mac-app`.

## Integration & invariants
- Dependencies: `rune-notify` (sits beside `rune`).
- Non-macOS targets must still type-check cleanly via safe stubs/no-ops where exposed cross-platform.
- Cross-update: changing quiet-relaunch env/protocol in `src/quiet.rs` -> update `scripts/mac-app`.
