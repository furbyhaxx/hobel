# AGENTS.md — rune-mermaid

Native Mermaid diagram parser, layout engine, and Rune vector renderer supporting 17 diagram types (flowcharts, sequence, state, class, ER, gantt, pie, mindmap, timeline, user journey, git graph, quadrant, XY chart, sankey, block, requirement, C4).

## Layout
- `src/graph/`, `src/sequence/`, `src/chart/`, `src/layout/`: per-diagram parsers and layout solvers.
- `src/canvas/`, `src/sheet.rs`: vector drawing onto Rune shapes/text.
- `src/error.rs`: parse/render diagnostics.

## Integration & invariants
- Dependencies: `rune`. Users: `crates/rune-kit` (`mermaid` feature), downstream apps.
- Never shell out to Node/Chromium or depend on JS runtimes; keep parsing and layout pure Rust and deterministic for headless/wasm targets.
- Cross-update: adding a new diagram type -> update supported-diagram list in root `AGENTS.md` and `src/lib.rs` doc header.
