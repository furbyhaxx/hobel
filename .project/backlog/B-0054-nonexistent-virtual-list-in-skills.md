---
document:
  type: "backlog-item"
  id: "B-0054"
  title: "Remove non-existent El::virtual_list references from bundled skills"
  description: "Two skill reference files tell app authors to use El::virtual_list / virtual_list, which is an internal module rather than a public API."
  status: "open"
  revision: 1
  created_at: "2026-12-23T10:44:33+01:00"
  updated_at: "2026-12-23T10:44:33+01:00"
  created_by: "agent"
  updated_by: "agent"
  changelog:
    - revision: 1
      reason: "Record references to non-existent El::virtual_list / virtual_list API in bundled skills"
      changes: ["Cite both skill files and list the actual public virtualization methods on El."]
  kind: "drift"
  priority: "P2"
  scope: [".agents/skills/hobel/references/core-architecture.md", ".agents/skills/hobel-performance/references/culprits-and-profiling.md"]
---

# Remove non-existent `El::virtual_list` references from bundled skills

## Current behavior

Two bundled skill references tell app authors to call `El::virtual_list` or `virtual_list`:

- `.agents/skills/hobel/references/core-architecture.md:32`: "**`El::virtual_rows` / `El::virtual_list`:** constructs only mounted viewport rows + overscan inside its closure."
- `.agents/skills/hobel-performance/references/culprits-and-profiling.md:9`: "Use `El::virtual_rows` / `virtual_list` and build each row inside its closure."

No public `El::virtual_list` method or `virtual_list` function exists anywhere in `crates/`. `virtual_list` is an internal module (`crates/hobel/src/el.rs:66`: `pub(crate) mod virtual_list;`). The public builder methods on `El` are:

- `El::virtual_rows` (`crates/hobel/src/el/virtual_rows.rs:102`)
- `El::virtual_cols` (`crates/hobel/src/el/virtual_rows.rs:142`)
- `El::virtual_grid` (`crates/hobel/src/el/virtual_rows.rs:189`)
- `El::virtual_sections` (`crates/hobel/src/el/virtual_rows/sections.rs:232`)
- `El::virtual_items` (`crates/hobel/src/el/items.rs:110`)

## Why it matters

App authors following the core architecture or performance skill try to call a method that does not exist in Hobel's public API.

## Done when

- Both skill files replace `El::virtual_list` / `virtual_list` with the real public methods (`El::virtual_rows`, and as appropriate `El::virtual_cols`, `El::virtual_grid`, `El::virtual_sections`, `El::virtual_items`).
- `python3 scripts/check_skills.py .` passes.
