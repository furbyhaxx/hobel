# Fluent follow-up verification

| Scenario | Host and settings | Result |
| --- | --- | --- |
| Existing native walkthrough | Windows, dark, debug gallery | The first launch drew its first frame after the replay's 10-second startup limit. A second launch of the same binary reached Overview, Notebook, detail, Preferences and search, and emitted `hobel-script-done 24 24.001`. These marks verify that the native replay ran. Visual comparison and spoken output require their own checks. |
| Priority fitting | Windows, standalone Rust unit tests | Both tests passed. They cover exact fit, trigger space, priority and pinned groups, and zero-width fallback. The mounted focus and resize scenarios remain separate checks. |
| Read-only table | Windows, Kit integration runtime | The focused test passed. It checks table and cell roles, logical coordinates, and suppression of sort, row activation and selection. |
| Table virtualization | Windows, Kit integration tests | 18 table tests passed, including bounded row construction at 10,000 rows with cell navigation enabled, 100,000-row legacy coverage and stable selection through sorting. One benchmark was ignored. |
| Existing gallery regression suite | Windows, gallery integration runtime | 21 tests passed, including archive grid sorting and activation, split action dispatch, responsive breadcrumbs, search resizing, IME, and Escape behavior. A new TagGroup focus test was added after that run. |
| Fluent package tests | Windows, optimized test profile | 53 tests passed across library and integration tests. They include the migrated TagPicker dismissal path, scoped color resolution, stale search response filtering, and command overflow. This run preceded the shared motion changes. |
| Gallery and focused component tests with motion policy | Windows, optimized test profile | 22 gallery tests and 8 focused tests passed. These include keyboard focus recovery after removing tags, reduced-motion policy for all transition roles, and modal and nested-flyout dismissal. The gallery run preceded the cell-navigation assertion. |
| Current gallery regression suite | Windows, optimized test profile | All 30 gallery tests passed, including grid selection and clearing, title-bar caret and selection across compact reflow, active suggestion exposure, and accent updates in a mounted and reopened scoped popover. The three scoped theme tests also passed, including isolation between two window runtimes and restoring inheritance after removing an override. |
| Overview appearance | Windows, offscreen performance build, 1280 × 800 at scale 1 | Inspected [light](appearance/light.png), [dark](appearance/dark.png) and [Night sky contrast fixture](appearance/contrast.png). The two-column Overview, compact caption and search layout remain consistent with the existing gallery. The contrast fixture uses black surfaces, visible outlines and lavender selection. It does not change Windows settings. |
| Grid cell navigation | Windows, gallery integration runtime | The archive test passed with Right Arrow updating the grid's accessible active descendant to the Words cell, followed by Enter opening the note. |
| Native archive replay | Windows, dark, debug gallery | Emitted the archive, archive-sorted, and archive-note-opened marks, followed by `hobel-script-done 10 10.017`. The gallery integration test checks the resulting selection and open note. |
| Popover motion trace before explicit immediate transition | Windows, debug headless gallery, 120 fps virtual clock | The standard-motion trace recorded CPU hitches. The reduced-motion trace showed the renderer's default fade still running and reported cut exits. The policy now uses an explicit immediate transition for reduced motion. Both are being rechecked with the performance build. |

Replay the existing walkthrough with:

```powershell
cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0004-fluent-ui/evidence/native-walkthrough.json
```

The [archive scenario](archive-grid.json) archives a note, changes the grid sort twice and opens the selected row with Enter. Run it against a build containing the new archive page:

```powershell
cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0006-fluent-follow-up/evidence/archive-grid.json
```

## Button variants

The Menus and windows page uses shared notebook commands for the Locations menu, the New note split action and the compound Open archive action. The [gallery tests](../../../../crates/hobel-fluent/examples/gallery/tests.rs) verify separate accessible split targets, the menu trigger's expanded state while the menu is open, single dispatch, independent disabled states, and dismissal by Escape and outside press. They also exercise a long compound label and description at 200% text size under light, dark and forced colors. The [command tests](../../../../crates/hobel-fluent/tests/commands.rs) verify checked and disabled menu entries. Spoken Windows verification is tracked in the accessibility matrix.

## Priority overflow

All six [command tests](../../../../crates/hobel-fluent/tests/commands.rs) passed. An RTL toolbar crossed the 248-point exact-fit boundary repeatedly and stayed stable at rest. An open overflow menu closed when widening removed its trigger, and keyboard focus returned to a visible command. Narrowing with focus on a moving command exposed its checked state in the overflow. The deep breadcrumb fixture verified all four ancestors with full accessible names and invoked a long-named ancestor. The gallery exercises the toolbar in Menus and windows and keyboard navigation from a compact note breadcrumb. The same CommandBar can be placed in a title-bar trailing slot, with caption insets handled by the title bar.

## Tags

Pickers shows a passive Field guide label, removable Flora and Fauna filters with a result summary, and the independent Observation tags picker. The gallery tests verify pointer and keyboard removal, stable focus and accessibility identity after reordering, next and previous fallback, duplicate display names, full accessible removal names for truncated labels, and disabled controls in an RTL wrapped group at 200% text. Removal updates the polite status node. All 29 gallery tests and all four editable-choice tests passed, including Backspace editing a nonempty draft while selected tags stay mounted. Spoken output remains on the host verification matrix.

## Accessibility matrix

The runtime tests inspect names, roles, values and focus from the same view code the desktop uses. Record spoken Windows results separately from the accessibility tree.

| Scenario | Reproduction and expected result | Evidence |
| --- | --- | --- |
| Grid | In Archive, Tab into the grid. Use Left and Right to read the two cells, Up and Down to change rows, Escape to clear selection, and Enter to open the current note. Sort both directions and repeat with an empty archive. The grid exposes grid cells and their logical positions. | Native replay and runtime active-cell assertion passed. The 30-test gallery run verified the empty archive, both sort directions, selection clearing without losing focus, and that the previously clipped Words cell scrolls fully into the 230-point grid viewport. Narrator remains pending. |
| Button and command menus | In Menus and windows, Tab to each split segment. Run the default action, open its alternate menu, Escape and reopen, then select an alternate command. Reduce the width and verify hidden commands retain their labels and state. | Gallery split action and Kit/Fluent command tests passed. Narrowing with a focused toggle moved focus to More commands. Enter opened the menu and preserved check and disabled state. Spoken menu announcements are pending. |
| Breadcrumb | Open a note from Notebook and narrow the window. Open More locations, dismiss with Escape, and use the menu to return to Notebook. | Compact runtime tests passed for focus restoration and navigation. Verify long localized names and spoken current location on Windows. |
| Search | Type into the title-bar search while resizing, choose with arrows and Enter, dismiss with Escape, and check IME confirmation before selection. In Pickers, repeat using only Search field notes at 200% text. | The 390 × 870 runtime test at 200% text passed for the in-content search after revealing it in the viewport. It checked the 68-point field height, focus, query separation and note activation. A separate 200% title-bar test exercises moving the search below the Windows caption band without remounting. |
| Tags | In Pickers, remove a focused filter with Delete and the last filter with Backspace. Check the next focus, then use Reset filters. In TagPicker, Backspace in a nonempty editor edits the query. | TagGroup focus recovery and the existing picker dismissal tests passed. Live removal speech is pending. |
| Window appearance | Compare light, dark, and Windows contrast. Change the system accent while a locally themed popover is open, then restore it. Move between 100% and 150% displays while checking caption hit bounds. | The contrast token tests and mounted local popover test passed. Moved a live dark Field Notes window across all available displays at 120, 96 and 96 DPI. Windows UI Automation reported Search notes with the same query, `river`, on each. The 150% setup, caption hit checks and live accents still use the earlier [Windows baseline](../../0004-fluent-ui/evidence/running/results.md#foreground-windows-verification) until rerun on the new surfaces. |
| Browser reflow | At 400% zoom, compare a 320 CSS px effective viewport. Tab through search and overflow, and verify that wide data scrolls inside the grid. | The library and gallery built for WebAssembly. In the browser at a 320 × 900 CSS px viewport, typing `river`, pressing Down and Enter opened the correct note. After archiving it, Tab, Down and Right exposed the Words cell with value 18 as the active descendant. The document scroll width matched the viewport at 320 and 1280 CSS px, and the archive screenshots showed both layouts. This used viewport emulation. Browser zoom at 400% is a separate check. |
| Workspace compilation | Windows, `cargo check --workspace --all-targets` | Passed, with existing vendor and framework warnings. |

In the native Archive replay, UI Automation reported Archive summary as a Table and Archived notes as a DataGrid. The Words cell exposed zero-based coordinates `[0, 1]` through GridItem. The baseline row exposed no SelectionItem pattern. With the updated adapter, the [selection replay](archive-grid-selection.json) reported `IsSelected=true` for the row and returned that row from the grid's Selection pattern. After Escape it reported `IsSelected=false` and an empty grid selection. The read-only summary row exposed no SelectionItem pattern in either state. Narrator speech remains pending.

## Native title-bar search

The current Windows gallery replay typed `river` in a 1240 × 800 logical-point window, then moved the same window to 360 × 640 logical points on the three available displays at 120, 96 and 96 DPI. UI Automation kept the query, ComboBox, Matching notes list and River walk observations list item throughout. Native hit tests returned client for the field, caption for free space beside it in the wide window, and the maximize and close codes for the corresponding buttons. Native maximize and restore commands passed. The physical drag and Snap Layouts replay stopped when Windows rejected pointer movement on the isolated desktop. Both need a foreground Windows session to rerun on this build.

Narrator was off before the run. Windows Settings did not expose its window on this desktop, and the keyboard shortcut did not start Narrator. Its process was absent afterward. The current replay therefore confirms UI Automation only. The remaining spoken check is to use Narrator Speech Recap on the current gallery after selecting a search result and after selecting and clearing the archive row.
| Popover motion | Run the [normal](../../../../scripts/motion-audit/scenarios/fluent-popover.json) and [reduced](../../../../scripts/motion-audit/scenarios/fluent-popover-reduced.json) scenarios with the performance profile, then analyze each trace with `--fail`. | Reduced motion passed with zero findings over 336 frames. Normal motion reported one first-open hitch at frame 52 (1,182.9 ms, versus a 1.02 ms median). The trace's `cpu_ms` field measures elapsed frame time, which can include waiting. The audit counts visible removals as input responses, and its regression test still flags abrupt removal when the scenario expects animation. |

A second normal-motion replay, while a Rust build was active, again peaked on frame 52 (3,592.6 ms). That frame carries the first Export details press. Build contention also raised the rest of the frame times, so this run confirms the location of the spike. Use a `hobel/frame-profile` build with `HOBEL_FRAME_LOG` and repeat with other builds idle to identify the stage responsible.

The `--profile perf --features hobel/frame-profile` replay measured 1,390.9 ms on that first open. Of that, 4.1 ms went to runtime update and 1,386.8 ms to encoding and submission. The frame used 1,309.4 ms of thread CPU time. The normal-motion animation median was 1.29 ms. The frame log identifies the rendering stage, and a narrower trace is needed to attribute the cost within that stage.

Opening the modal drawer first moved the hitch to the drawer's opening frame. The drawer took 635.6 ms, including 632.9 ms to encode and submit. The subsequent popover opening took 4.4 ms total. Both controls fade an isolated layer. This identifies a first-use cost shared by the overlays and gives a way to test Hobel's isolation pipeline warmup while retaining the fade.

The gallery now opts into native isolation pipeline warmup. A Windows dark-mode native replay opened Export details five seconds after the first frame and closed it two seconds later. Both builds reached the final replay mark. The cold baseline opening frame took 497.1 ms, with 494.1 ms in encoding. With warmup, the opening frame took 5.3 ms, with 0.75 ms in encoding. This is one before-and-after pair. Headless tooling still compiles the effect on first use.

The gallery test toggles reduced motion while Export details is entering. Before the fix the popover was still at 0.146 opacity on the next frame. The updated runtime completed the entrance on that frame, restored focus on dismissal, and reopened at full opacity. All 31 gallery tests and 71 motion tests passed. One motion benchmark was skipped. The motion unit test also verified that finishing presence does not stop an independent opacity animation.
