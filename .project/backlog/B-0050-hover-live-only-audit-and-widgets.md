---
document:
  type: "backlog-item"
  id: "B-0050"
  title: "Reconcile hobel audit hover rule and skill guidance with widget hover callbacks"
  description: "hobel audit flags every .on_hover/.on_hover_change call without live_only within 6 lines, including hobel-kit and hobel-fluent widgets whose APIs take no Tx."
  status: "open"
  revision: 1
  created_at: "2026-12-23T10:44:33+01:00"
  updated_at: "2026-12-23T10:44:33+01:00"
  created_by: "agent"
  updated_by: "agent"
  changelog:
    - revision: 1
      reason: "Record mismatch between hobel audit's hover rule, the performance skill, and framework widgets"
      changes: ["Cite audit.rs, culprits-and-profiling.md, and affected hobel-kit and hobel-fluent widget sites."]
  kind: "drift"
  priority: "P2"
  scope: ["crates/hobel-cli/src/audit.rs", "crates/hobel-kit/src/**", "crates/hobel-fluent/src/**", ".agents/skills/hobel-performance/**", ".agents/skills/hobel/**"]
---

# Reconcile `hobel audit` hover rule and skill guidance with widget hover callbacks

## Current behavior

The performance skill lists non-`live_only` hover handlers as an audit finding to fix:

- `.agents/skills/hobel-performance/references/culprits-and-profiling.md:13`: "`layout handler without live_only` / `hover kept in state` | Forces full commit/layout on pointer move or scroll | Drive continuous updates via `Live<T>` + `Tx::live_only()`, and use `.hover_fill(..)` / `.press_fill(..)` instead of storing hover in `S`."

`hobel audit` implements that rule purely syntactically (`crates/hobel-cli/src/audit.rs:201-204,394-406`): every `.on_hover(`, `.on_hover::<`, `.on_hover_change(`, or `.on_hover_change::<` without the text `live_only` in the following 6 lines is flagged as `"hover kept in state"`.

Multiple widgets in `hobel-kit` and `hobel-fluent` use `.on_hover` / `.on_hover_change` without `live_only`, and some expose public callbacks without `&mut Tx` so callers cannot call `live_only()` even if they wanted to:

- `crates/hobel-kit/src/overlays/hover_card.rs:118-121,134-137` (`HoverCard::on_hover` and `on_hover_tx` attach `.on_hover_change(...)` with no `live_only`).
- `crates/hobel-kit/src/chart/mod.rs:34-35`, used by `LineChart::on_hover` (`crates/hobel-kit/src/chart/line.rs:111-114`) and `BarChart::on_hover` (`crates/hobel-kit/src/chart/bar.rs:102-105`), takes no `&mut Tx`.
- `crates/hobel-kit/src/overlays/popup_list.rs:155` (`PopupList` `bind_item` calls `.on_hover(...)` with no `live_only`).
- `crates/hobel-fluent/src/editable_choice.rs:614` (option `.on_hover(...)` with no `live_only`).
- `crates/hobel-fluent/src/search_suggestions.rs:191` (result row `.on_hover(...)` with no `live_only`).

Other non-`live_only` hover sites exist in `crates/hobel-kit/src/headless/menu_bar.rs:209`, `crates/hobel-kit/src/headless/rating.rs:294`, `crates/hobel-kit/src/overlays/menu/mod.rs:91`, `crates/hobel-kit/src/shell/tab_strip.rs:420`, and `crates/hobel-fluent/src/carousel.rs:171`. By contrast, `crates/hobel-kit/src/diff/view.rs:141-142`, `crates/hobel-kit/src/shell/split.rs:604-609`, `crates/hobel-kit/src/shell/tab_strip.rs:377-380`, and `crates/hobel-fluent/src/toast.rs:106-108` call `tx.live_only()` on at least one branch.

## Why it matters

`hobel audit --strict` and the performance skill present every non-`live_only` hover handler as a performance defect, yet Hobel's own widgets rely on semantic hover callbacks (chart readouts, popup suggestion highlight, hover-card close timers) that intentionally update state and cannot use `.hover_fill(..)` alone or, in public `Fn(&mut S, ..)` signatures, `tx.live_only()`.

## Done when

- The contract distinguishes continuous hover styling (use `.hover_fill(..)` / `Live<T>` + `tx.live_only()`) from discrete semantic hover state (readouts, suggestion highlights, delayed hover-card dismissal).
- `crates/hobel-cli/src/audit.rs`, the affected `hobel-kit` / `hobel-fluent` widget callbacks or doc comments, and `.agents/skills/hobel-performance/references/culprits-and-profiling.md` (plus `.agents/skills/hobel/SKILL.md` if affected) agree on when `live_only` is required and when a finding is expected.
- `python3 scripts/check_skills.py .` passes.
