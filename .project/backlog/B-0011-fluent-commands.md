---
document:
  type: "backlog-item"
  id: "B-0011"
  title: "MenuBar, CommandBar, Ribbon and Toolbar"
  description: "Share command identity, enabled state, label and shortcut across menu items and toolbar buttons."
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
  priority: "P2"
  scope: ["crates/hobel-kit/**", "crates/hobel-fluent/**"]
---

## Current behavior

Kit has Toolbar, Menu and context_menu. The gallery opens context commands by secondary click or Shift+F10. Application menu headers, grouped ribbon commands and command overflow need Fluent components. See `crates/hobel-kit/src/shell/toolbar.rs:16`.

## Work

Share command identity, enabled state, label and shortcut across menu items and toolbar buttons. Add a keyboard-driven MenuBar, resizable CommandBar with overflow, and a ribbon with named groups on selectable tabs.

## Design guidance

Menus group commands, a toolbar keeps frequent actions within reach, and an adapting command bar can move secondary actions to overflow. [Menu](https://fluent2.microsoft.design/components/web/react/core/menu/usage) · [Toolbar](https://fluent2.microsoft.design/components/web/react/core/toolbar/usage) · [CommandBar](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/command-bar)

## Acceptance

Switch top-level menus with arrows, open a submenu, dismiss one level with Escape and activate a shortcut once. Shrink the window until commands overflow. A disabled or checked command reports the same state in the ribbon and in the overflow menu.
