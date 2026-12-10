---
document:
  type: "backlog-item"
  id: "B-0008"
  title: "CalendarView and time and color pickers"
  description: "Expose an inline CalendarView using the same date model as the picker."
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

DateField and DatePicker already render a calendar. Kit provides a civil-date grid, segmented time entry and an HSV picker. A field popup and a standalone calendar serve different layouts. Field Notes exposes TimeField and ColorPicker with a spectrum, swatches and hex entry. See `crates/hobel-kit/src/controls/time_field/mod.rs:60`.

## Work

Expose an inline CalendarView using the same date model as the picker. Add a TimePicker flyout over the time segments. Complete ColorPicker with editable channel/hex values, preview and optional alpha. Keep conversion, bounds and keyboard editing in Kit.

## Design guidance

Use an inline calendar when dates need context. Time entry needs an explicit hour cycle. The color picker combines a spectrum and precise numeric entry. [CalendarView](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/calendar-view) · [TimePicker](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/time-picker) · [ColorPicker](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/color-picker)

## Acceptance

Exercise a leap day and month transition, disabled date limits, RTL weekday order, 12/24-hour time and minute steps. Cancel a picker without committing. Verify keyboard color edits, invalid hex recovery and that swatches have names independent of their color.
