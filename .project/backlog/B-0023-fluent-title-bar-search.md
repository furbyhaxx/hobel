---
document:
  type: "backlog-item"
  id: "B-0023"
  title: "Extract reusable Fluent title-bar search"
  description: "Make the integrated search interaction reusable while applications own query sources and navigation."
  status: "open"
  revision: 5
  created_at: "2026-12-11T08:09:02+01:00"
  updated_at: "2026-12-16T15:18:09+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 5
      reason: "Verify spoken search dismissal and reopening"
      changes: ["Confirmed retained focus, query and collapsed speech after Escape."]
  kind: "feature"
  priority: "P2"
  scope: ["crates/hobel-fluent/**","crates/hobel-kit/**","crates/hobel/**"]
---

# Finish reusable Fluent title-bar search verification

[PLAN-0015](../plans/0015-fluent-follow-up/plan.md#3-title-bar-search-b-0023) owns the execution sequence.

## Current implementation and evidence

`crates/hobel-fluent/src/search_suggestions.rs` exports `SuggestingSearchBox`, bindings, result states and query-aware results on Kit suggestion state. Field Notes uses it in the title bar and content. Existing tests cover stale responses, IME, Escape, selection and compact reflow. A native replay retained the query and correct UIA search nodes across available displays; native hit tests and programmatic maximize/restore passed. See the [verification log](../plans/0015-fluent-follow-up/evidence/verification.md).

Speech Recap confirmed the field name, collapsed state, suggestion availability, selected result, count and editor title. It did not explicitly say expanded. Escape retained focus and the query. Reopening announced suggestions once and identified the selected option. See [control speech](../plans/0015-fluent-follow-up/evidence/verification.md#control-speech-and-focus). At 100% the Snap flyout opened, keyboard snapping retained the query, dragging restored the window and native close worked. Direct pointer zone selection and the 150% pass remain open.

## Resolution

1. Run the gallery replay on a foreground Windows desktop with the real pointer. Populate search, resize across wide and compact layouts, drag free title-bar space, open the maximize Snap Layouts flyout, choose a zone, and use the native close button. Repeat hit checks at 100% and 150% DPI; record whether a physical mixed-monitor transition was possible.
2. Use Narrator Speech Recap to check the accessible field name, expanded state, result count, active option and committed result. Check no duplicate status announcements. Record speech separately from UIA properties.
3. Fix any drag-region, caption inset, focus, announcement or editor-identity failure in Hobel, Kit or Fluent as appropriate; rerun the search integration tests and affected native replay.

## Acceptance

- The same editor and query survive reflow; IME, stale-result protection, selection and dismissal continue passing automated tests.
- Real pointer drag, Snap Layouts and close behavior work alongside search at both tested DPI settings, and the spoken search interaction is verified.

References: [Searchbox](https://fluent2.microsoft.design/components/web/react/core/searchbox/usage), [AutoSuggestBox](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/auto-suggest-box), [Windows title bar](https://learn.microsoft.com/en-us/windows/apps/develop/title-bar).
