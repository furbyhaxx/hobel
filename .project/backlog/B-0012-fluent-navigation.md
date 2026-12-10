---
document:
  type: "backlog-item"
  id: "B-0012"
  title: "NavigationView, NavigationRail, tabs and breadcrumb overflow"
  description: "Extract destination and pane composition into NavigationView with a named NavigationRail/IconRail mode."
  status: "open"
  revision: 1
  created_at: "2026-12-10T11:00:00+01:00"
  updated_at: "2026-12-10T11:00:00+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 1
      reason: "Track the remaining Fluent component work and its shared Hobel dependencies"
      changes: ["Recorded existing implementation, design references and acceptance criteria"]
  kind: "feature"
  priority: "P1"
  scope: ["crates/hobel-kit/**", "crates/hobel-fluent/**"]
---

## Current behavior

PaneMode and NavigationItem support the gallery pane, icon rail and compact menu. BreadcrumbBar composes actionable ancestors and a current heading. Exhibit selectors are currently buttons. Kit owns TabStrip, TabNav and roving focus. See `crates/hobel-fluent/src/shell.rs:1`.

## Work

Extract destination and pane composition into NavigationView with a named NavigationRail/IconRail mode. Use Kit tab selection for TabBar/TabList and an associated panel. Implement breadcrumb overflow with accessible ancestor names.

## Design guidance

Navigation links change destinations. Tabs switch between related panels. Breadcrumbs expose the path to the current location and keep ancestors actionable. [Nav](https://fluent2.microsoft.design/components/web/react/core/nav/usage) · [NavigationView](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/navigationview) · [TabList](https://fluent2.microsoft.design/components/web/react/core/tablist/usage) · [Breadcrumb](https://fluent2.microsoft.design/components/web/react/core/breadcrumb/usage)

## Acceptance

Keep selection and focus through pane-to-rail resize, back navigation and RTL. Tab once into a tablist, use arrows or Home/End, and expose the active panel. Collapse a long breadcrumb at narrow widths and navigate to a hidden ancestor.
