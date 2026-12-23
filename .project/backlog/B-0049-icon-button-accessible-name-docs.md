---
document:
  type: "backlog-item"
  id: "B-0049"
  title: "Reconcile IconButton accessible-name guidance and doc examples"
  description: "Skill guidance requires .label(..) unconditionally while IconButton::help also supplies the accessible name and two doc examples omit both."
  status: "open"
  revision: 1
  created_at: "2026-12-23T10:44:33+01:00"
  updated_at: "2026-12-23T10:44:33+01:00"
  created_by: "agent"
  updated_by: "agent"
  changelog:
    - revision: 1
      reason: "Record mismatch between IconButton skill rules, doc comments, and doc examples"
      changes: ["Cite SKILL.md, ui-ux-craft.md, actions.rs, and metrics.rs."]
  kind: "drift"
  priority: "P2"
  scope: ["crates/hobel-kit/src/controls/actions.rs", "crates/hobel-kit/src/tokens/metrics.rs", ".agents/skills/hobel/**"]
---

# Reconcile `IconButton` accessible-name guidance and doc examples

## Current behavior

The bundled skill states that icon buttons always need `.label(..)`:

- `.agents/skills/hobel/SKILL.md:135`: "Icon-only controls need `.label(..)`."
- `.agents/skills/hobel/references/ui-ux-craft.md:24`: "`IconButton` (always pass `.label(..)`)"

The implementation and doc comments in `hobel-kit` also accept `.help(..)` as the accessible name when `.label(..)` is omitted:

- `crates/hobel-kit/src/controls/actions.rs:538-540` (`IconButton::label`): "An icon says nothing to a screen reader, so give every icon button one, here or through `Self::help`."
- `crates/hobel-kit/src/controls/actions.rs:545-547` (`IconButton::help`): "Also supplies the accessible label when `Self::label` was not set, and the description when it was."
- `crates/hobel-kit/src/controls/actions.rs:604,609-611`: `build` passes `self.label.or(self.help)` to `.label(l)` and omits `description` when `self.label` is `None` so the text is not announced twice.

At the same time, two doc-comment examples build an `IconButton` with neither `.label(..)` nor `.help(..)`:

- `crates/hobel-kit/src/controls/actions.rs:472`: `IconButton::new(&icons::PLUS).build(&kit)`
- `crates/hobel-kit/src/tokens/metrics.rs:92`: `IconButton::new(k.glyph.close).control_size(ControlSize::Regular).build(&k)`

## Why it matters

The skill overstates the API contract by omitting `.help(..)` as a valid accessible-name source, while `hobel-kit`'s own doc examples demonstrate creating unnamed icon buttons that screen readers cannot announce and `TestApp::a11y_issues` flags.

## Done when

- Both doc-comment examples (`crates/hobel-kit/src/controls/actions.rs:472` and `crates/hobel-kit/src/tokens/metrics.rs:92`) set `.label(..)` (or `.help(..)`).
- `.agents/skills/hobel/SKILL.md:135` and `.agents/skills/hobel/references/ui-ux-craft.md:24` match `IconButton`'s actual contract (`.label(..)` or `.help(..)`, noting when to pass both).
- `python3 scripts/check_skills.py .` passes.
