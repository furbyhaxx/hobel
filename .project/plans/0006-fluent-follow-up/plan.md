---
document:
  type: "plan"
  id: "PLAN-0006"
  title: "Complete the Fluent 2 follow-up for Hobel"
  description: "Implementation sequence, dependencies and verification for the remaining Fluent 2 gaps."
  status: "published"
  revision: 11
  created_at: "2026-12-11T08:09:02+01:00"
  updated_at: "2026-12-11T10:46:12+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 11
      reason: "Identify the foreground Windows and browser checks still outstanding"
      changes: ["Recorded verified native provider and motion behavior and named the remaining host exercises"]
---

# Complete the Fluent 2 follow-up for Hobel

Field Notes should let developers try a real data grid, reusable action variants, responsive command surfaces, integrated search, scoped themes and standalone tags in one desktop app. The same interaction behavior should work for callers who use Kit without Fluent. This plan starts from the [Field Notes implementation and Windows replay](../0004-fluent-ui/evidence/running/results.md#foreground-windows-verification).

Use [Microsoft's Fluent 2 React catalog](https://fluent2.microsoft.design/components/web/react/) for component behavior and [Fluent for Windows](https://fluent2.microsoft.design/components/windows) for the desktop shell. Treat HTML accessibility guidance as a description of the roles and relationships Hobel needs to expose through each host. The existing gallery navigation and synthetic Field Notes data give every addition a place to run.

## Progress and dependencies

The [verification log](evidence/verification.md) records native archive grid selection and clearing, title-bar search across displays, and focus moving to command overflow. The WebAssembly gallery was exercised at a 320 CSS pixel viewport with no document overflow. Reduced-motion replay and the live policy-change tests passed. The native normal-motion replay improved after pipeline warmup, while cold headless rendering still reports a first-open hitch.

The export appearance preview uses a nested theme for buttons and its open popover. A mounted test confirmed that changing the scoped accent keeps the open popover mounted and rethemes it. The contrast and density tests validate resolved tokens. The remaining host check is a live system accent change.

The pickers exhibit also has standalone removable filters. TagPicker uses the same tag renderer, and an independent group has a keyboard focus recovery test. The existing gallery suite passed after correcting archive keyboard activation and preserving the editor's history when clearing search.

| Slice | Backlog or evidence | Start condition | Deliverable |
| --- | --- | --- | --- |
| 0 | [B-0026](../../backlog/B-0026-fluent-accessibility-verification.md) | Start here | Record the existing native, compact and accessibility baseline |
| 1 | [B-0020](../../backlog/B-0020-fluent-data-grid.md) | Record the table and shell baseline | Table and DataGrid plus an interactive gallery surface |
| 2 | [Verified](evidence/verification.md#button-variants) | Existing button and menu coverage recorded | MenuButton, SplitButton and CompoundButton |
| 3 | [Verified](evidence/verification.md#priority-overflow) | Existing overflow behavior recorded | Shared Kit width fitting with CommandBar and breadcrumb adoption |
| 4 | [B-0023](../../backlog/B-0023-fluent-title-bar-search.md) | Integrated search replay recorded | Reusable search and migrated gallery. Title-bar slots can use the shared command fitting policy. |
| 5 | [B-0019](../../backlog/B-0019-fluent-theme-provider.md) | Default theme captures recorded | Local token provider and overlay inheritance |
| 6 | [Verified](evidence/verification.md#tags) | TagPicker behavior recorded | Standalone Tag and TagGroup and shared picker rendering |
| 7 | [B-0025](../../backlog/B-0025-fluent-motion-policy.md) | B-0019 ships | Shared motion policy for themed components |
| 8 | [B-0026](../../backlog/B-0026-fluent-accessibility-verification.md) | Slices 1–7 have completed their focused checks | Resolve regressions, rerun the full matrix and document host coverage |

Theme and tags can proceed independently. Grid and button work use today's theme API and can ship before the provider. Search reuses existing Kit suggestions and can ship with the current title-bar layout.

## Slice 0 — Baseline

1. Run the [existing native walkthrough](../0004-fluent-ui/evidence/native-walkthrough.json) and open Kit's table example. Record the crate revision, host, DPI, text scale and theme. Capture existing navigation, focus restoration, search, caption hit behavior, and light/dark/contrast views. Reuse the prior captures when their conditions match and record which ones were reused.
2. Add an evidence table under this plan's `evidence/` with columns for scenario, expected behavior, command or steps, host/settings, result and evidence link. Start with native Windows and a compact viewport. Record what the accessibility tree shows and what Narrator actually announces in separate columns or rows.
3. Reuse the baseline scripts and synthetic fixtures throughout the plan. Backlog B-0026 stays open until the final run.

## Slice 1 — Table and DataGrid

1. Read `crates/hobel-kit/src/containers/table.rs` and `crates/hobel-kit/tests/integration/table.rs`. Establish what current virtualization, selection, scrolling and accessible grid roles provide. Use the existing builder and `TableStyle` and keep any new grid interaction or semantics in Kit. If the accessibility backend loses logical row/column coordinates, fix and test the bridge in Hobel.
2. Add Fluent table and grid builders with a consistent default palette, state styling and layout. Define how static and interactive modes expose focus, selection and sort state. Use stable keys for row data and cells. Keep the application responsible for row data and command effects, including sort policy. Match `Button` and `EditableChoice` builder conventions for new public APIs.
3. Add a static summary and a working archive grid to the Field Notes gallery. Use synthetic data for virtualization and resize cases. Keep an existing user path into archived notes, and connect row activation to a visible app result.
4. Run Kit unit and table integration tests, Fluent tests, and a native replay. Capture header alignment, focus, hover, sorting, selection and a narrow grid. Verify bounded row construction at 10,000 rows and Narrator's header and selection announcements. Ship when the grid is usable through the gallery and its public example can be followed by an app developer.

## Slice 2 — Button variants

Compose each variant from `button.rs` and the Kit button/menu behavior. Implement the menu trigger first and reuse it as the secondary split segment. Expose the compound support text through the description. Showcase an action with a default, one menu-only action and one labeled compound action. Gate on separate split focus, keyboard activation and dismissal, accessible names and wrapping.

## Slice 3 — Priority overflow

Extract and test the Kit width fitting policy before wiring it into `command_bar.rs` and `breadcrumb.rs`. Use measured widths at the resolved scale, an explicit trigger budget and stable item keys. Verify the migration against wide, exact-fit and compact scenarios. Add a scripted resize while focus is on a moving item, including an open menu. Keep caption insets in Hobel window geometry when reusing the policy in a title-bar slot.

## Slice 4 — Title-bar search

Promote the behavior in `crates/hobel-fluent/examples/gallery/search.rs` into a reusable composition around `SearchBox` and Kit's existing suggestion state. Keep processing and navigation callbacks with the app and use existing latest-wins request support for async sources. Replace gallery-private interaction wiring and prove wide and compact modes use one editor identity. Exercise IME, async updates, focus return and the draggable region from the native replay.

## Slice 5 — Scoped theme

Add resolved semantic roles with compatible defaults before introducing scope lookup. Use a nested and a sibling scope to verify invalidation, and run the check with a live overlay that inherits its trigger's scope. Carry effective text and accent contrast into new component styles and preserve the system-forced colors. Keep per-window caption policy in `FluentTheme::for_window`.

## Slice 6 — Tags

Extract the existing chip rendering into a public Fluent Tag with an app-owned model, then add group layout and keyboard behavior. Migrate the internal TagPicker path through the same component while keeping its public constructor. Compare picker behavior before and after and show standalone filter tags updating visible results in Field Notes.

## Slice 7 — Motion

Define and resolve motion presets alongside the effective theme, using Hobel's existing animation runtime. Migrate overlays first and one representative disclosure or navigation transition next. Add normal and reduced-motion scenarios to the audit, including rapid close/reopen and a complete settle interval. Run a visible native sequence alongside the virtual-clock checks.

## Slice 8 — Accessibility closure

Re-run the baseline and complete the matrix for all slices. Treat focus traps, clipped controls, unreadable focus, stale selection announcements, and broken native window interactions as acceptance failures on supported hosts. Fix each in its owning layer and rerun the affected row. Document the host and limits of spoken results and distinguish native text scale, mixed-monitor DPI, narrow window stress and browser zoom.

### Foreground Windows and browser follow-ups

| Check | Reproduction | Current evidence |
| --- | --- | --- |
| Narrator speech | On a foreground Windows desktop, use Speech Recap after selecting a search match, selecting and clearing an archive row, and removing an active filter. Check the current control name, state and each explicit status utterance. | Windows UI Automation and runtime live-status checks passed. Narrator did not start on the isolated desktop. |
| Physical drag and Snap Layouts | With title-bar search populated, drag from free space, open the maximize flyout, select a snap zone, then close the window with the native close button. Repeat the hit checks at 100% and 150% DPI. | Native hit testing and maximize/restore passed at the available DPI settings. The current desktop rejected pointer movement. |
| System appearance while an overlay is open | Open Export appearance, change the Windows accent and contrast, verify both the scoped overlay and a sibling, then restore the original settings. | A mounted overlay, separate-window runtime and forced-color fixture were tested. The system Settings window was unavailable on the isolated desktop. |
| Browser zoom | In a desktop browser with page zoom controls, zoom to 400% and exercise search, command overflow and horizontal grid navigation. | The in-app browser passed the 320 CSS px reflow check using the viewport override. It did not expose actual browser zoom. A standalone Chrome run with a disposable profile failed before loading the gallery because its GPU process could not start on this desktop. |

## Verification and closeout

Run from repository root. Use the focused package tests on every product slice and the existing Windows replay for shell changes.

```sh
cargo check -p hobel-fluent --all-targets
cargo test -p hobel-fluent -p hobel-kit
cargo test -p hobel-fluent --example gallery
cargo run -p hobel-kit --example table
cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0004-fluent-ui/evidence/native-walkthrough.json
python scripts/check_artifacts.py .
```

For framework changes also run `cargo test -p hobel`. For browser changes run `cargo check-wasm` and use the representative harness for zoom. For motion, add Fluent scenarios to `scripts/motion-audit/run.sh` and run the recorder and `analyze.py --fail` against those scenario traces with their scripts, per the [motion audit README](../../../scripts/motion-audit/README.md). Run `cargo check --workspace --all-targets` at integration before merging.

- Close each item in the commit that resolves it. Delete its backlog file and pointer with the required artifact trailer, and replace that plan link with the acceptance evidence. Keep the plan's progress and remaining gates current in the same commit.
- Publish a changelog fragment when a slice can change app output or break an app build. Update the crate's component inventory and add one runnable example per new public family through the gallery.
- The plan is complete when all eight entries are resolved, the gallery exercises the new APIs through normal app actions, and the matrix gives reproducible results or an explicit follow-up for a host that could not be exercised.
