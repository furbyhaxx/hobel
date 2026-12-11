---
document:
  type: "plan"
  id: "PLAN-0006"
  title: "Complete the Fluent 2 follow-up for Hobel"
  description: "Implementation sequence, dependencies and verification for the remaining Fluent 2 gaps."
  status: "published"
  revision: 13
  created_at: "2026-12-11T08:09:02+01:00"
  updated_at: "2026-12-11T13:17:33+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 13
      reason: "Plan resolution from the implemented state and current verification results"
      changes: ["Linked detailed remaining backlog items, ordered the work and specified host and test gates"]
---

# Complete the Fluent 2 follow-up for Hobel

Finish the existing Fluent 2 follow-up using the implemented Field Notes gallery and shared Hobel/Kit primitives. [Microsoft's React component catalog](https://fluent2.microsoft.design/components/web/react/) describes web components; [Fluent for Windows](https://fluent2.microsoft.design/components/windows) points to WinUI for Windows conventions. Do not assume that a React pattern is automatically native Windows behavior.

## Current state and execution order

The [verification log](evidence/verification.md) records the exact existing commands, captures and host limitations. Button variants, command/breadcrumb overflow and standalone tags have focused automated coverage and gallery examples. Fluent Table/DataGrid, reusable title-bar search, scoped themes and motion policy are implemented; their remaining work is detailed below. Package tests, gallery tests, WebAssembly builds and workspace compilation have passed. The Hobel core suite still has a reproducible image comparison failure.

| Order | Item | Start and remaining outcome |
| --- | --- | --- |
| 1 | [B-0019](../../backlog/B-0019-fluent-theme-provider.md) | Audit explicit scope propagation and verify live Windows accent and contrast while an overlay is open. |
| 2 | [B-0020](../../backlog/B-0020-fluent-data-grid.md) | Establish native header association and verify actual Narrator output; fix the owning layer if necessary. |
| 3 | [B-0023](../../backlog/B-0023-fluent-title-bar-search.md) | Finish physical title-bar, Snap Layouts and spoken search checks. |
| 4 | [B-0025](../../backlog/B-0025-fluent-motion-policy.md) | Investigate the intermittent loading timing finding and finish motion audits and native visual checks. |
| 5 | [B-0026](../../backlog/B-0026-fluent-accessibility-verification.md) | Run the cross-control keyboard, speech, appearance, actual text scaling, DPI and browser zoom matrix after relevant fixes. |
| 6 | [B-0027](../../backlog/B-0027-cpu-gpu-image-parity.md) | Diagnose the independent core image comparison failure and restore the full core test gate. |
| 7 | Integration | Re-run affected suites, the full required gates and native checks; update evidence and close each resolved item with the implementation that resolves it. |

Items 1–4 and 6 can be investigated independently. The final matrix depends on the relevant product fixes; it need not wait to collect evidence for unaffected components. A missing foreground desktop is a host constraint, not a passed check.

## 1. Scoped themes (B-0019)

Read `crates/hobel-fluent/src/theme_scope.rs`, `theme.rs`, their tests and the gallery Export appearance example. The current scope is an explicit value passed to triggers and overlays; test the supported contract before deciding whether a generic inherited context primitive is needed.

- Confirm nested/sibling scope resolution, memo invalidation, override removal, open/reopened overlays and cross-window isolation. Preserve forced system colors and per-window caption policy.
- On foreground Windows, save the original accent/mode and contrast, open the scoped overlay, change both, compare scoped and sibling content and native captions, and restore the settings. Record actual versus simulated coverage separately.
- Gate: B-0019 acceptance, focused Fluent and gallery tests, and uncustomized light/dark/contrast appearance comparisons.

## 2. Table and DataGrid (B-0020)

Read `crates/hobel-fluent/src/table.rs`, `crates/hobel-kit/src/containers/table.rs`, its integration tests and the Windows accessibility adapter. Existing native UIA exposes coordinates, selection and header sort properties, but this does not establish that cell-to-header relationships or spoken announcements work.

- Query actual Table/TableItem and Grid/GridItem relationships for the running static table and interactive grid. Compare with Microsoft's platform contract; test only supported semantics and do not infer a speech result from an ARIA property.
- If a relationship is missing, implement it in the generic owner and test logical coordinates, headers, virtualization and sorting without associating another table's nodes.
- Use Narrator Speech Recap for header, selection, clear and both sort directions. Exercise empty and narrow grids and selection through remount.
- Gate: Kit table integration tests including the 10,000-row fixture, Fluent/gallery tests and recorded native provider and spoken results.

## 3. Title-bar search (B-0023)

Read `crates/hobel-fluent/src/search_suggestions.rs`, `search_box.rs`, `title_bar.rs` and the gallery search tests. Existing tests cover stale query results, keyboard/IME behavior and editor identity across compact reflow.

- On foreground Windows, enter a query, resize and move between 100% and 150% displays, drag the noninteractive caption, open Snap Layouts and select a zone, and use the close control. Repeat caption hit checks at both scales.
- Record Narrator's actual field, expanded state, active suggestion and committed-result speech. Check Escape, focus restoration and duplicate announcements.
- Fix native hit testing in Hobel, shared suggestion or focus behavior in Kit/Hobel, and Fluent composition in Fluent. Re-run the affected tests and native script.

## 4. Motion (B-0025)

Read `crates/hobel-fluent/src/motion.rs`, the gallery loading scene and `scripts/motion-audit/README.md`. Normal and reduced popover audits passed after isolation warmup; the loading scene has intermittent first-input timing findings with no identified cause.

- With builds idle, run the committed normal/reduced popover, drawer and loading scenarios using `--profile perf`. Collect paired alternating runs and frame-stage timings, including all outliers, before attributing the loading cost.
- Fix an established actionable cause at its owner. Do not prewarm unrelated effects or relax a budget to hide the result. Repeat the same measurements after a change.
- Inspect native normal and reduced-motion sequences, rapid reopen, preference change during entry, status delivery and idle settling. Distinguish headless timings from displayed frames.

## 5. Accessibility matrix (B-0026)

Use [verification.md](evidence/verification.md) as the running matrix. For every row record host, actual settings, reproduction, expected and observed result, and evidence. Test keyboard and Narrator for grid, button menus, overflow, breadcrumb, search, tags and progress/error states; accessibility-tree inspection alone is not speech verification.

Verify actual Windows 200% text scale, live contrast and accent, 100%/150% mixed-DPI transition, reduced motion, plus a desktop browser at actual 400% zoom. The existing 320 CSS px viewport test supports reflow analysis but does not replace browser zoom; simulated scale does not replace system text scale. Keep horizontal scrolling local to wide tabular content. Restore any modified system settings.

If an environment cannot run a scenario, leave the row and its backlog item open with a named follow-up. Do not claim a passed acceptance from a previous build or an emulated substitute.

## 6. Core renderer test gate (B-0027)

Reproduce `render::cpu_boot::shade::tests::valid_image_matches_gpu_byte_for_byte` on the Windows test host and record backend, format and actual mismatches. Compare CPU and GPU shading, color conversion and quantization to identify the first divergence. Fix the implementation or fixture supported by evidence; change tolerance only when a documented independent precision bound justifies it. Re-run the focused test and the full Hobel suite.

## 7. Integration, evidence and closeout

Run from the repository root; use the existing scripts and synthetic data. Run focused tests after each fix, then:

```sh
cargo check -p hobel-fluent --all-targets
cargo test -p hobel-fluent -p hobel-kit
cargo test -p hobel-fluent --example gallery
cargo test -p hobel
cargo check --workspace --all-targets
cargo check-wasm
python scripts/check_artifacts.py .
```

Use the [native walkthrough](../0004-fluent-ui/evidence/native-walkthrough.json), the [archive scenario](evidence/archive-grid.json), and the scripts under `scripts/motion-audit/scenarios/`; record commands, host, settings and observations in [verification.md](evidence/verification.md). Motion audits must use the documented recorder and `analyze.py --fail`. A successful compilation, provider property or screenshot does not by itself establish physical interaction or Narrator speech.

For app-facing changes add a changelog fragment, update the component inventory where needed, and provide a runnable gallery example. Close a backlog item in the same commit as its verified resolution, remove its pointer and use the required artifact deletion trailer. Update this plan and references in that commit. Complete the plan only after all items and required gates are resolved; leave host-dependent work visibly open until actually exercised.
