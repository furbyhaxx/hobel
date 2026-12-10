# AGENTS.md — hobel-edit

Attributed single-line and rich text-editing model (`TextEdit`), undo history, IME composition, multi-caret, key/direction motion, and HTML clipboard import/export.

## Layout
- `src/model.rs`, `src/marks.rs`, `src/multi_caret.rs`: core `TextEdit`, inline `Mark`s (including atomic `Mark::Pill`), paragraph blocks, multi-caret.
- `src/input.rs`, `src/ime.rs`, `src/keys.rs`, `src/caret_motion.rs`, `src/direction_keys.rs`: key/IME event handling and wrapped-line caret movement.
- `src/display.rs`, `src/display_map/`: display mapping between source bytes and laid-out text.
- `src/history.rs`: bounded undo/redo groups.
- `src/html.rs`, `src/html/`, `src/format.rs`: rich-text HTML serialization/parsing.

## Integration & invariants
- Dependencies: `hobel-core`, `hobel-text`. Users: `crates/hobel` (re-exported), `crates/hobel-kit` (`TextInput`, `CodeEditor`).
- Keep all indices valid UTF-8 char boundaries and keep `Mark::Pill` atomic across deletes, selections, and IME edits.
- Cross-update: changing IME composition or selection invariants -> check native IME bridges in `crates/hobel/src/platform/{macos,win32,wayland,android,web}` and `crates/hobel/src/platform/android/ime_window.rs`.
