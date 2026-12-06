---
document:
  type: "backlog-item"
  id: "B-0001"
  title: "Android Back closing the text toolbar keeps the selection"
  description: "Native text fields collapse the selection when Back closes the toolbar; Rune keeps it"
  status: "open"
  revision: 1
  created_at: "2026-12-06T20:25:41+01:00"
  updated_at: "2026-12-06T20:25:41+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "open point left after the Android parity plan closed"
      changes: ["created"]
  kind: "drift"
  priority: "P3"
  scope: ["crates/rune/android/**"]
---

## Current behavior

With text selected and the floating toolbar (Cut, Copy, Paste) open, Back closes the toolbar first
(`RuneView.onKeyPreIme` and the overlay-priority `OnBackInvokedCallback`, both ending in
`RuneSelectionOverlay.dismissToolbar`, `crates/rune/android/src/main/java/dev/rune/RuneSelectionOverlay.kt:124`).
The selection and its touch handles stay.

## Target behavior

In Android's own `EditText`, the same Back finishes the action mode and collapses the selection to a
caret. Decide which one Rune follows:

- Collapse like `EditText`: matches what Android users expect from every native field.
- Keep the selection: the user can open the toolbar again with a tap, and nothing is lost.

If collapsing, `dismissToolbar` needs to ask Rune to collapse the selection of the focused field
(a new host-to-Rust call), and `ANDROID.md` ("Back" section) needs the new wording.

## Why it matters

Small, but it is the one Back step in the text-editing flow where Rune differs from native fields.
