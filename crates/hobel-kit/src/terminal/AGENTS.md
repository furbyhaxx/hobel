# AGENTS.md — terminal

- `screen.rs` defines the borrowed snapshot contract. Preserve a row's digest between snapshots when its cells and wraps are unchanged. Different rows written in one chunk still need independent damage identifiers.
- `buffer.rs` provides bounded ANSI playback, not a full VT parser or transport. Keep past rows within both history limits; leave PTY and file I/O outside Kit.
- `view.rs` reuses native grid rows and their accessible text runs. Reserve the outer memo for whole-view reuse; don't rebuild or reshape an unchanged row just because the cursor moved.
- `input.rs` encodes transport bytes. Keep clipboard text inside the bracketed-paste envelope even if it includes an end marker.
