---
document:
  type: "backlog-item"
  id: "B-0023"
  title: "Extract reusable Fluent title-bar search"
  description: "Make the integrated search interaction reusable while applications own query sources and navigation."
  status: "open"
  revision: 1
  created_at: "2026-12-11T08:09:02+01:00"
  updated_at: "2026-12-11T08:09:02+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 1
      reason: "Track a gap found in the Fluent 2 audit"
      changes: ["Added implementation scope and acceptance criteria"]
  kind: "feature"
  priority: "P2"
  scope: ["crates/hobel-fluent/**","crates/hobel-kit/**","crates/hobel/**"]
---

# Extract reusable Fluent title-bar search

See [PLAN-0006](../plans/0006-fluent-follow-up/plan.md#slice-4--title-bar-search) for sequence and verification.

## Current behavior

`SearchBox` builds an input and anchored suggestion surface. Field Notes owns keyboard adaptation, drawing and selecting results, clearing and route changes. It already uses Kit's `SuggestionState` and keeps the editor mounted across title-bar layout changes. [SearchBox](../../crates/hobel-fluent/src/search_box.rs#L9) · [Gallery keyboard handling](../../crates/hobel-fluent/examples/gallery/search.rs#L37)

## Target behavior

- Add a reusable search builder and state API that composes `TextEdit`, Kit suggestions, Fluent search styling and title-bar slots. Accept app-supplied stable result IDs, labels, search status, commit action and optional footer. Keep query processing, matching and route focus destinations with the app.
- Define transitions for idle, pending, results, empty and failed. For asynchronous sources, associate results with the query/request that produced them and ignore stale completions after edits, clearing or cancellation. Synchronous sources supply results directly.
- Reuse one editor identity while the title bar resizes. Respect caption bounds and exclude the interactive search surface from window dragging. Anchor the list to the actual field and keep results on-screen. Preserve existing `SearchBox` helpers.
- Document keyboard behavior. Arrows move among enabled results and reveal the active option. IME confirmation takes precedence over Enter choosing a result. Escape dismisses the list while retaining the query. A second Escape with a closed list may clear the query. Tab exits without committing.

## Acceptance

- Migrate Field Notes and confirm typing, clearing, submitting, pointer selection, and keyboard route navigation continue working at wide and compact sizes. Verify selection, caret and editing focus survive a width change and search controls leave native caption behavior intact.
- Test stale/out-of-order results, empty and error states, Escape, Tab, delayed results, focus loss and IME composition. Verify the suggestion list exposes expanded and active-option semantics, reports results and commits without duplicate announcements.
- Exercise a native integrated title bar and an in-content example with the same search control. Verify native drag beside search and maximize/snap/close interactions on Windows.

Fluent Searchbox covers input and suggestion behavior. The Windows title bar guidance covers interactive regions and caption reservations. [Searchbox](https://fluent2.microsoft.design/components/web/react/core/searchbox/usage) · [AutoSuggestBox](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/auto-suggest-box) · [Windows title bar](https://learn.microsoft.com/en-us/windows/apps/develop/title-bar)
