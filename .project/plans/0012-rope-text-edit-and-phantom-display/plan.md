---
document:
  type: "plan"
  id: "PLAN-0012"
  title: "Rope-backed TextEdit and DisplayMap phantom-text affinity"
  description: "Back hobel-edit TextEdit with a rope/sum-tree for 50+ KB and multi-MB documents, add delta-based grouped undo and incremental line invalidation, and extend DisplayMap with phantom-text affinity for inlay hints, inline completions, and diagnostics."
  status: "draft"
  revision: 1
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-10T14:52:18+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Initial plan derived from RES-ui-framework-landscape-2026 (Floem editor-core/phantom_text, Freya RopeEditor)"
      changes: ["Created PLAN-0012 covering rope-backed TextEdit, grouped delta undo, and phantom-text DisplayMap"]
---

# Rope-backed TextEdit and DisplayMap phantom-text affinity

## Outcome

Editing a 100 KB Markdown note or a 5 MB source file in `TextEdit` / `hobel-kit::CodeEditor` stays under **1 ms per keystroke** instead of reshaping the whole buffer, while preserving every existing Hobel invariant: rich `Mark`s, atomic `Mark::Pill` objects, paragraph blocks, multi-caret, HTML clipboard, and native IME across macOS, Windows, Wayland, Android, iOS, and web. `DisplayMap` gains first-class phantom-text affinity so `CodeEditor` can render inlay hints, ghost inline completions, and inline diagnostics with exact caret movement and hit testing.

## Progress

- **Done** — `crates/hobel-edit/src/` (`model.rs`, `marks.rs`, `pills.rs`, `multi_caret.rs`, `history.rs`, `ime.rs`, `display_map/mod.rs`), `crates/hobel-kit/src/code_editor/mod.rs`, research note `research/27-long-note-editing.md`.
- **Now** — Slice 1: rope buffer storage (`ropey` or compact B-tree) with O(log N) line/UTF-16 indexing and delta-based grouped undo.
- **Next** — Slice 2: per-paragraph incremental Parley shaping & `CodeEditor` viewport line virtualization.
- **Later** — Slice 3: `DisplayMap` phantom-text kinds & cursor affinity (inlay hints, inline completions, inline diagnostics) + document decoration trait.

## Current behavior and entry points

| Area | Current files |
|---|---|
| TextEdit buffer & editing | `crates/hobel-edit/src/{model,replace,typing,marks,pills,multi_caret,ime}.rs` |
| Undo history | `crates/hobel-edit/src/history.rs`, `crates/hobel-edit/src/history_tests.rs` |
| Display map | `crates/hobel-edit/src/display_map/{mod,edit,tests}.rs` |
| Code editor widget | `crates/hobel-kit/src/code_editor/` |
| Text shaping & layout | `crates/hobel-text/src/`, `crates/hobel/src/runtime/commit/text_layout.rs` |

Today `TextEdit` stores a contiguous `String` and reshapes the full buffer on edits, which degrades linearly on 50+ KB documents (`PLAN.md` §9 risk #2). `DisplayMap` already handles concealed ranges, replacements, and IME preedits, but does not model typed phantom-text affinity (left vs right cursor gravity around inlay hints and ghost text).

## Slice 1 — Rope storage and delta-based grouped undo

**Goal:** swap the internal buffer of `TextEdit` to a rope without breaking public APIs or rich-text invariants, and replace full-snapshot undo entries with compact edit deltas.

- [ ] Evaluate `ropey` (MIT, zero-unsafe or audited) vs a small B-tree rope storing byte, char, UTF-16, and line counts per node (UTF-16 summaries make iOS `UITextInput` and Android `InputConnection` O(log N)).
- [ ] Migrate `crates/hobel-edit/src/model.rs` and `replace.rs` to operate on rope slices without flattening to `String` on frame/edit hot paths.
- [ ] Update `marks.rs`, `pills.rs`, and `multi_caret.rs` to adjust byte ranges via rope edit deltas; ensure IME preedit composition tracks committed vs preedit spans cleanly (Freya `RopeEditor` regression cases).
- [ ] Upgrade `history.rs` to store reversible `EditDelta` groups (word/typing coalescing, explicit transaction boundaries, bounded memory cap) inspired by Floem `editor-core`, keeping undo/redo O(edit size) instead of O(document size).

**Tests:**
- All existing `crates/hobel-edit` tests (`rich_tests`, `pill_copy_tests`, `multi_caret_tests`, `history_tests`, `secure_tests`, `direction_keys_tests`) pass unchanged.
- New large-document benchmark/test: 10,000 sequential edits in a 2 MB buffer complete without quadratic blowup and with bounded undo memory.

**Done when:** `TextEdit` passes all existing tests plus 2 MB edit/undo/IME/UTF-16 stress tests with zero full-buffer `to_string()` on keystroke paths.

## Slice 2 — Per-paragraph incremental shaping and viewport line virtualization

**Goal:** only reshape dirty paragraphs/lines when editing a large document.

- [ ] Track dirty line/paragraph ranges from each `EditDelta` in `TextEdit`.
- [ ] In `crates/hobel/src/runtime/commit/text_layout.rs` and `crates/hobel-kit/src/code_editor/`, shape and cache paragraphs independently (bounded LRU in entries and bytes) and mount only visible + overscan lines via `virtual_rows` / `PLAN-0011`.
- [ ] Measure `--profile perf` paired runs on a 500 KB note and a 2 MB Rust file: target < 1 ms CPU per keystroke at 120 Hz.

**Tests:**
- Differential test verifying paragraph-cached layout matches single-buffer layout on wrapped lines, bidi paragraphs, selection rects, and caret motion.

**Done when:** typing in a 2 MB file reshapes only the edited paragraph(s) and keeps frame CPU under budget.

## Slice 3 — `DisplayMap` phantom-text affinity and decorations (sparse)

- Extend `crates/hobel-edit/src/display_map/mod.rs` with typed `PhantomKind` (`ImePreedit`, `Placeholder`, `InlineCompletion`, `InlayHint`, `Diagnostic`) and explicit `Affinity` (`Before` / `After`), adapted from Floem's `phantom_text.rs`.
- Add bidirectional model ↔ display column conversion, hit-testing, and selection-boundary tests so clicking or arrowing across an inlay hint or ghost completion never traps the caret.
- Expose a clean `CodeDecorations` trait on `hobel-kit::CodeEditor` for consumers to plug in LSP inlay hints, inline AI completions, and diagnostics.

## What not to do

- Never replace `TextEdit` wholesale with Floem's `editor-core` or Freya's `RopeEditor`; Hobel's rich marks, atomic pills, HTML clipboard, and multi-platform IME contract must remain first-class.
- Never introduce a second parallel coordinate-mapping layer beside `DisplayMap`.
- Never flatten the entire rope to a `String` during frame paint or hit testing.
