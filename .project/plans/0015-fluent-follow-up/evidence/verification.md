# Fluent follow-up verification

## Windows verification on 2026-12-16

### Foreground Narrator check

With the Windows desktop active, launched Field Notes and Narrator, focused Search notes, entered `river`, pressed Down and Enter, then archived the opened note. Speech Recap identified Search notes as a collapsed combo box with a popup. It announced suggestions available, then Matching notes and River walk observations as selected, one of one. The editor identified Title and the same note. The history contained no repeated result count or explicit expanded announcement.

With two archive rows, clicked Words, moved through the cells with the arrow keys, changed the sort order and cleared selection with Escape. Narrator named the Archived notes grid, both column headers, row and column positions and both ascending and descending sort on the Words cell. It also reported the selected row's cell as non-selected. Escape produced no clear-selection message. Narrator was turned off after this check.

Kit now propagates row selection to cells in cell navigation mode. Hobel maps checked grid cells to AccessKit selection and web `aria-selected`. Escape announces `Label::SelectionCleared` when it clears a nonempty selection while focus stays on a cell.

Use the [paced replay](search-grid-speech.json) in a foreground window with Narrator enabled. For example, run the following from the repository root and open Speech Recap after the last mark.

```sh
cargo run -p hobel-fluent --features hobel/tooling --example gallery -- --window-script .project/plans/0015-fluent-follow-up/evidence/search-grid-speech.json
```

For the separate tree check, replace `--window-script` with `--size 1280x800 --fps 5 --frames 335 --tree target/speech-tree.json --tree-at 10,15,19,24,35,41,47,61 --script`. The rebuilt gallery showed the active result, dismissal and reopening, then the note editor and the archive. The selected row and both cells reported selected at 41 seconds and unselected at 47 seconds. The active cell stayed on Words and the live region contained Selection cleared. The final Words header reported descending order.

The rebuilt gallery completed the native replay at `hobel-script-done 66 66.000`. With Narrator active, Speech Recap identified the Archived notes data grid, both column names and two rows. It read Spring route sketch as selected in Note, row one of two, then 7 as selected in Words, ascending, column two of two. Escape produced “Selection cleared” and “non-selected”. After reverse sorting, 7 remained focused, now non-selected in Words, descending, row two of two. The empty archive, narrow horizontal reveal, RTL focus and virtual remount cases are covered by gallery and Kit tests. Narrator was switched off.

### Control speech and focus

On the same Windows desktop at 100% text, used the performance gallery with Narrator and checked Speech Recap after keyboard navigation. Each popup should name its button and first item, then return to the same button on Escape.

| Scene and action | Observed speech and focus |
| --- | --- |
| overlays, Tab between split actions and press Enter on More ways to start | New note and More ways to start were separate buttons. The latter was collapsed with a popup. Open scratchpad was a menu item. Escape returned to More ways to start, collapsed. |
| overlays, Enter on Locations, Down, Escape | Locations was a collapsed button with a popup. Open notebook and Open archive were menu items. Escape returned to Locations, collapsed. |
| overlays, End on the Notebook commands toolbar, Enter, Escape | More commands was a collapsed button with a popup. Open scratchpad was a menu item. Escape restored More commands, collapsed. |
| editor, snap left and Shift+Tab from Archive note | Narrator announced Page path navigation and Notebook, button. The parent remained visible at this width. |
| pickers, Delete on Remove Flora filter and Backspace on Remove Fauna filter | Narrator announced Removed Flora filter and moved to Remove Fauna filter. Removing the last filter announced Removed Fauna filter and focused Reset filters. |
| loading, activate Prepare summary then Try unavailable notebook | Each named button was followed by Finding notes for the route summary. The first ended with Route summary ready. The second ended with Notebook unavailable. You can try the local notebook. |

In title search, typed `riv`, pressed Down and Escape. The list disappeared, leaving Search notes focused with `riv`. Typing `e` reopened it. Narrator announced Suggestions available once and River walk observations selected, one of one. Insert+Tab read the active option again on request. After Escape, Insert+Tab read Search notes, rive, combo box, collapsed, has popup. Narrator conveyed opening through the suggestion announcement and active item. Explicit expanded speech remains unconfirmed. Narrator was turned off after the check.

### Live Windows appearance

On the Windows remote desktop, opened Components → Menus and windows → Preview export accent in the performance gallery. Starting conditions were Dark for Windows and apps, manual blue (#0078D4), contrast None and 100% text. Changing the system accent to pink changed the Components selection marker and tint. The trigger and mounted Change accent action stayed teal. Restoring blue and switching to Light changed the sibling surfaces, navigation and caption glyphs to the light palette while the dark local popover retained its colors. Returned to Dark, then applied Night sky. The mounted trigger, action and navigation selection all switched to lavender on black with black button text. The caption controls and borders became yellow. The local override yielded to the system palette. Restored None and confirmed the original accent, Windows and app modes and contrast flag.

In Accessibility → Text size, changed 100% to 200% and applied. The Archive page switched to menu navigation with the search field below the caption. The Words heading was truncated and the search text remained at its original size. Restored 100%. The gallery now increases column width with system text size, and the title, input, suggestion rows and footer use scaled styles. The gallery test checks the 68-point field and 120-point result at double text size. Repeated the 200% Windows check with the rebuilt gallery. Words and its descending arrow were fully visible, the focus outline stayed on 7 and the caption and search placeholder visibly enlarged. Restored and verified 100%. The desktop capture timed out during the second suggestion check, so the enlarged result is covered by the gallery test.

### Windows caption and snapping

At 100% display scaling, Win+Z displayed six numbered layouts. The flyout belongs to Explorer and the gallery's pointer target could not select it directly. With `river` entered and the popup open, Win+Left snapped the window to the left half (694 pixels). Search moved below the caption and retained focus, the query and River walk observations. Dragging the empty caption restored the unsnapped window. Win+Up returned to a wide 1388-pixel layout with the same query, caret and result. Clicking the native close glyph closed only that gallery. Repeat the pointer flyout check and the 150% pass on a suitable host.

The saved browser permission denied the local gallery origin, so actual 400% zoom remains open.

### Renderer and core suite

Ran `cargo test -p hobel --lib valid_image_matches_independent_reference -- --nocapture` with `WGPU_BACKEND=dx12`, `HOBEL_GPU_LOG=1` and each adapter selected via `WGPU_ADAPTER_NAME`. The log confirmed the adapter for each run. Both passed before and after the transaction change. Each renderer stayed within one byte per channel of the independent reference for all 6,144 pixels.

| DX12 adapter | Pixels differing between CPU and GPU | Maximum channel difference |
| --- | ---: | ---: |
| Intel(R) Graphics | 1,020 | 2 |
| Microsoft Basic Render Driver (WARP) | 40 | 1 |

The initial core suite failed only `default_tx_is_small_and_boxes_nothing`. Windows measured 432 bytes against a 400-byte limit. The transaction now stores the focused path and link ID as boxed strings and keeps activation bounds in the existing cold storage. All 15 focused cold-storage, link geometry and link menu tests passed. With `HOBEL_PAINT_KEEP_STRICT=1`, `cargo test -p hobel --no-fail-fast` passed 7,081 tests including doctests. The default suite ignored 16 library and three integration tests. No renderer tolerance changed.

### Fluent and accessibility matrix

Windows reported one remote display at 1388 × 1298. The following results distinguish scripted window input, runtime tests, provider tests and offscreen rendering. No Windows preference was modified.

| Check | Reproduction and expected result | Observed result and remaining work |
| --- | --- | --- |
| Scoped colors | Open **Preview export accent** in `--scene overlays`. Change the accent, dismiss and reopen. The trigger and popup should agree while siblings keep the window theme. | The gallery and scope tests passed, including removing overrides, updating a memo, separate windows and switching the mounted popup to forced colors and back. The example passes the same scope to the trigger, content and Kit surface. The [live appearance check](#live-windows-appearance) passed. |
| Appearance | Render Overview at 1280 × 800 with `--scale 1 --settle --snap` and `--tree` in light, dark and dark with `HOBEL_CONTRAST=night-sky`. Check search, navigation and card boundaries. | Inspected all three captures. Search and both columns remained visible. The contrast fixture showed white outlines and lavender selection. See the [live text check](#live-windows-appearance). |
| Grid | Run the Kit table tests and Windows adapter table tests. Expect logical header relationships, sorting and stable selection after virtual remount. | Kit passed including the 10,000-row selection test. All three adapter tests passed in an isolated copy of the vendored source with the workspace lockfile and winit patch. They covered native TableItem headers, nested tables, spans and remount. Speech Recap confirmed both sort directions, cell headers, selection and clearing. |
| Search and caption | Run the two native scripts below with the dark performance gallery. Expect navigation to reach search and the sorted archive to open a note. | Both reached the final marks, `hobel-script-done 24 24.000` and `hobel-script-done 10 10.000`. Gallery tests passed for compact reflow, keyboard focus and IME. See [the native check](#windows-caption-and-snapping) for drag, snapping and close. |
| Keyboard and announcements | Run the Fluent and Kit suites with strict paint reuse and the gallery example tests. Expect single dispatch, correct focus after dismissal or removal, and progress and error delivery under reduced motion. | 1,262 package tests passed with four ignored, including all 51 Kit accessibility tests. All 31 gallery tests passed. Speech Recap covered search and grid. Continue with split and menu buttons, overflow, breadcrumbs, tags and progress/error. |
| Browser zoom | Build the gallery example for `wasm32-unknown-unknown` and serve the wasm-bindgen output with the three Inter faces. At 400% zoom, check search, command overflow, grid navigation and document width. | The build and binding generation passed. The browser denied access to the local origin. Repeat in an authorized desktop browser and record the effective viewport and grid-local scrolling. |

### Motion measurements

Ran `scripts/motion-audit/run.sh target/fluent-pass1 fluent` with a fresh output directory for each pass, builds idle, Intel DX12, 1280 × 800 and 120 Hz. Each performance build recorded alternating normal and reduced scenes with frame profiling. Headless elapsed times include encoding and submission but exclude presentation and pipeline setup.

The first three pairs reproduced a 21-frame fade on the reduced drawer header, body and footer. The trigger also animated its hover paint. The panel now suppresses descendant entrances under immediate presence, and button interaction paint follows the same policy. Loading completion and failure are timer events. The reduced script marks their expected cuts separately from the initiating presses.

Escape removed visible elements in the trace's removal list. The analyzer previously classified a frame with only removals as idle. The synthetic tests check visible removal, invisible removal and a following empty frame. Rechecking passes 4–6 with the corrected analyzer and running pass 7 from scratch returned zero findings for all six scenarios with `analyze.py --fail`. Each pair recorded 336 frames per popover, 312 per drawer and 624 per loading run. The final normal/reduced animating frame counts were 165/3, 151/2 and 564/2 respectively. No timing budget or allowlist changed.

Loading release times in milliseconds, in run order. Each cell gives elapsed / update / encode and submit. Frame 52 starts the notebook request. Frame 400 starts the unavailable request.

| Pass | Normal 52 | Reduced 52 | Normal 400 | Reduced 400 |
| --- | --- | --- | --- | --- |
| 1 | 3.84 / 1.00 / 2.84 | 1.35 / 0.93 / 0.42 | 1.25 / 0.74 / 0.51 | 0.80 / 0.64 / 0.16 |
| 2 | 3.48 / 1.04 / 2.44 | 1.27 / 0.91 / 0.36 | 1.24 / 0.74 / 0.51 | 2.14 / 1.10 / 1.03 |
| 3 | 3.42 / 0.90 / 2.53 | 1.75 / 1.22 / 0.54 | 1.19 / 0.69 / 0.50 | 0.94 / 0.76 / 0.18 |
| 4 | 4.08 / 1.26 / 2.82 | 2.39 / 1.58 / 0.81 | 1.51 / 0.72 / 0.80 | 1.23 / 0.93 / 0.31 |
| 5 | 3.68 / 1.03 / 2.65 | 1.68 / 1.09 / 0.59 | 1.37 / 0.86 / 0.50 | 0.90 / 0.72 / 0.17 |
| 6 | 3.37 / 0.91 / 2.46 | 2.20 / 1.43 / 0.77 | 1.24 / 0.73 / 0.52 | 0.83 / 0.67 / 0.16 |
| 7 | 3.46 / 0.92 / 2.54 | 2.06 / 1.38 / 0.69 | 1.07 / 0.62 / 0.44 | 1.12 / 0.66 / 0.46 |

The first three normal/reduced first-request medians were 3.48/1.35 ms. The next three were 3.68/2.20 ms. The earlier over-budget first release did not recur. These runs establish neither its cause nor a speedup. See the native run below for the separate desktop checks.

### Native motion replay

Ran the performance gallery on Windows Intel DX12 with `--scene overlays --window-script scripts/motion-audit/scenarios/fluent-popover.json`, then the drawer script on the same scene and the loading script on `--scene loading`. Repeated each with the scene suffix `-reduced-motion` and script suffix `-reduced.json`. The reduced scenes set the gallery preference directly. All six native runs emitted `hobel-script-done`. Both popover scripts exercised open, Escape, reopen and close. In the visible reduced scene, Enter displayed About export and Got it with keyboard focus on the trigger. After dismissal, four Tab presses reached Overlay settings. The reduced loading run marked ready at 2.800 s and failed at 4.301 s. The native status bar exposed “Notebook unavailable. You can try the local notebook.” At rest, all six processes showed zero additional CPU time over a four-second sample at Windows process timer resolution.

On a subsequent interactive run, Windows Animation effects started Off. Enter on Overlay settings immediately displayed Export settings and moved focus to Close. Escape restored the initiating button. Prepare summary kept focus, showed the placeholder and exposed a progress bar and Finding notes announcement. Switched Animation effects On during loading. Retrying showed the outgoing summary fading into the placeholder. The drawer then focused Close while the panel was still entering. Foreground input was intermittent (`GetCursorPos`, 0x80070005). The [control speech check](#control-speech-and-focus) confirmed completion and error announcements.

With Animation effects On, Enter on About export focused Got it while the popover was still translucent. It settled to an opaque panel. Escape and four Tabs reached Overlay settings. Pressed Enter, Escape, Enter in quick succession and immediately switched Animation effects Off in Windows Settings. The final Enter and switch input together took 143 ms. The drawer settled open with focus on Close. Escape restored Overlay settings. Confirmed Animation effects was back to Off. This measures the input interval only. The gallery test `reduced_motion_takes_effect_during_popover_animation_and_rapid_reopen` checks the frame-level response deterministically.

### Integration

After the grid and text scale changes, 1,263 Fluent and Kit tests and 31 gallery tests passed. Workspace all-targets, Fluent all-targets and WebAssembly checks passed. The first full core rerun failed an address comparison after a CJK paragraph relayout. The assertion compared a new allocation with a saved address that could be reused after deallocation. The test now holds the old layouts through the comparison and still requires text and paint epoch changes. The focused tests and full four-thread rerun passed (7,081 passed and 19 ignored including doctests).

After the motion fix, `cargo test -p hobel-fluent -p hobel-kit --no-fail-fast` passed 1,263 tests with four benchmarks ignored. The new drawer test checks the close control, body and footer on the first frame. All 31 gallery tests passed again. The Fluent all-targets check, workspace all-targets check, `cargo check-wasm`, artifact and skill validation and synthetic analyzer tests passed. Python checks used `PYTHONUTF8=1`. Clippy completed with existing warnings in the breadcrumb, suggestion and snippet code and dependencies.

## Earlier verification

| Scenario | Host and settings | Result |
| --- | --- | --- |
| Existing native walkthrough | Windows, dark, debug gallery | The first launch drew its first frame after the replay's 10-second startup limit. A second launch of the same binary reached Overview, Notebook, detail, Preferences and search, and emitted `hobel-script-done 24 24.001`. These marks verify that the native replay ran. Visual comparison and spoken output require their own checks. |
| Priority fitting | Windows, standalone Rust unit tests | Both tests passed. They cover exact fit, trigger space, priority and pinned groups, and zero-width fallback. The mounted focus and resize scenarios remain separate checks. |
| Read-only table | Windows, Kit integration runtime | The focused test passed. It checks table and cell roles, logical coordinates, and suppression of sort, row activation and selection. |
| Table virtualization | Windows, Kit integration tests | 18 table tests passed, including bounded row construction at 10,000 rows with cell navigation enabled, 100,000-row legacy coverage and stable selection through sorting. One benchmark was ignored. |
| Sorted selection and remount | Windows, Kit table integration harness | All 18 table tests passed with one benchmark ignored. The expanded 10,000-row test sorts the selected row, scrolls it out of the virtualized viewport, verifies selection while it is unmounted, and scrolls back to confirm the same row is selected when remounted. |
| Standalone Kit table baseline | Windows, offscreen, dark, 760 × 480 at scale 1 | Inspected the built `hobel-kit` table example. The five columns aligned with their headers, the focused row retained a visible outline, long target names were ellipsized, and the footer showed 100,000 artifacts and one selected row. The separate native gallery replay covers Windows UI Automation selection. |
| Existing gallery regression suite | Windows, gallery integration runtime | 21 tests passed, including archive grid sorting and activation, split action dispatch, responsive breadcrumbs, search resizing, IME, and Escape behavior. A new TagGroup focus test was added after that run. |
| Fluent package tests | Windows, optimized test profile | 53 tests passed across library and integration tests. They include the migrated TagPicker dismissal path, scoped color resolution, stale search response filtering, and command overflow. This run preceded the shared motion changes. |
| Gallery and focused component tests with motion policy | Windows, optimized test profile | 22 gallery tests and 8 focused tests passed. These include keyboard focus recovery after removing tags, reduced-motion policy for all transition roles, and modal and nested-flyout dismissal. The gallery run preceded the cell-navigation assertion. |
| Current gallery regression suite | Windows, optimized test profile | All 30 gallery tests passed, including grid selection and clearing, title-bar caret and selection across compact reflow, active suggestion exposure, and accent updates in a mounted and reopened scoped popover. The three scoped theme tests also passed, including isolation between two window runtimes and restoring inheritance after removing an override. |
| Overview appearance | Windows, offscreen performance build, 1280 × 800 at scale 1 | Inspected [light](appearance/light.png), [dark](appearance/dark.png) and [Night sky contrast fixture](appearance/contrast.png). The two-column Overview, compact caption and search layout remain consistent with the existing gallery. The contrast fixture uses black surfaces, visible outlines and lavender selection. It does not change Windows settings. |
| Grid cell navigation | Windows, gallery integration runtime | The archive test passed with Right Arrow updating the grid's accessible active descendant to the Words cell, followed by Enter opening the note. |
| Fluent motion and scoped contrast | Windows, optimized Fluent library test binary | All seven tests passed. The navigation indicator fades under normal motion and lands on the first frame under reduced motion. The scoped-theme fixture switches to system contrast and back while the local override is mounted, checking the effective highlight and isolation of a second window runtime. |
| Open scoped popover during system theme changes | Windows, gallery runtime test | With the popover open, a simulated switch from dark to light and a new system accent changed the window canvas while both the scoped trigger and its popover retained their local accent. The same mounted popover then adopted the forced-color highlight and returned to its local accent when contrast was cleared. The live Windows check is recorded above. |
| Gallery regression after headless warmup | Windows, optimized test profile | All 31 gallery tests passed. They include the mounted overlay switching to forced colors and back, archive cell focus and selection, text-scaled title-bar search, and a motion-preference change during popover entry. |
| Native archive replay | Windows, dark, debug gallery | Emitted the archive, archive-sorted, and archive-note-opened marks, followed by `hobel-script-done 10 10.017`. The gallery integration test checks the resulting selection and open note. |
| Popover motion baseline | Windows, debug headless gallery, 120 fps virtual clock | The standard-motion trace recorded CPU hitches. The reduced-motion trace showed the renderer's default fade still running and reported cut exits. The subsequent performance-profile results are recorded below. |

Replay the existing walkthrough with:

```powershell
cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0015-fluent-follow-up/evidence/native-walkthrough.json
```

The [archive scenario](archive-grid.json) archives a note, changes the grid sort twice and opens the selected row with Enter. Run it against a build containing the new archive page:

```powershell
cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0015-fluent-follow-up/evidence/archive-grid.json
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
| Grid | In Archive, Tab into the grid. Use Left and Right to read the two cells, Up and Down to change rows, Escape to clear selection, and Enter to open the current note. Sort both directions and repeat with an empty archive. The grid exposes grid cells and their logical positions. | Native replay and runtime active-cell assertion passed. The 30-test gallery run verified the empty archive, both sort directions, selection clearing without losing focus, and that the previously clipped Words cell scrolls fully into the 230-point grid viewport. The [foreground replay](#foreground-narrator-check) confirmed header, selection and sort speech. |
| Button and command menus | In Menus and windows, Tab to each split segment. Run the default action, open its alternate menu, Escape and reopen, then select an alternate command. Reduce the width and verify hidden commands retain their labels and state. | Gallery split action and Kit/Fluent command tests passed. Narrowing with a focused toggle moved focus to More commands. Enter opened the menu and preserved check and disabled state. Spoken menu announcements are pending. |
| Breadcrumb | Open a note from Notebook and narrow the window. Open More locations, dismiss with Escape, and use the menu to return to Notebook. | Compact runtime tests passed for focus restoration and navigation. The deep-path fixture preserved full accessible names for long ancestors and invoked one with the keyboard. Spoken current location remains pending. |
| Search | Type into the title-bar search while resizing, choose with arrows and Enter, dismiss with Escape, and check IME confirmation before selection. In Pickers, repeat using only Search field notes at 200% text. | The 390 × 870 runtime test at 200% text passed for the in-content search after revealing it in the viewport. It checked the 68-point field height, focus, query separation and note activation. A separate 200% title-bar test exercises moving the search below the Windows caption band without remounting. |
| Tags | In Pickers, remove a focused filter with Delete and the last filter with Backspace. Check the next focus, then use Reset filters. In TagPicker, Backspace in a nonempty editor edits the query. | TagGroup focus recovery and the existing picker dismissal tests passed. Live removal speech is pending. |
| Right-to-left and long labels | Use the RTL fixtures for grid cell navigation, command fitting and the wrapped TagGroup. Open a long compound action at 200% text. | Runtime tests verified mirrored grid order, stable overflow across the exact-fit boundary, removal focus in the wrapped tag group and a complete compound label and description in light, dark and forced colors. |
| Progress, errors and disabled controls | Start Prepare summary and Simulate unavailable. Repeat with reduced motion and retry, then open the command overflow while a disabled item is present. | Gallery and command tests verified progress and terminal states, polite and assertive status delivery in the accessibility tree, disabled commands retaining their state in overflow and focus returning to the initiating command. Screen reader speech remains pending. |
| Window appearance | Compare light, dark, and Windows contrast. Change the system accent while a locally themed popover is open, then restore it. Move between 100% and 150% displays while checking caption hit bounds. | The contrast token tests and mounted local popover test passed. Moved a live dark Field Notes window across all available displays at 120, 96 and 96 DPI. Windows UI Automation reported Search notes with the same query, `river`, on each. See the 100% caption and live accent checks above. The mixed-DPI transition remains open. |
| Browser reflow | At 400% zoom, compare a 320 CSS px effective viewport. Tab through search and overflow, and verify that wide data scrolls inside the grid. | The library and gallery built for WebAssembly. In the browser at a 320 × 900 CSS px viewport, typing `river`, pressing Down and Enter opened the correct note. After archiving it, Tab, Down and Right exposed the Words cell with value 18 as the active descendant. The document scroll width matched the viewport at 320 and 1280 CSS px, and the archive screenshots showed both layouts. This used viewport emulation. Actual zoom remains unverified. A disposable Firefox profile made no requests to the local gallery server and produced no startup capture. |
| In-app browser zoom retry | Windows, 1,280 × 720 in-app browser | The WebAssembly gallery opened. Sending the browser zoom-in shortcut left the viewport at 1,280 × 720 with device pixel ratio 1, so it did not establish browser zoom. The temporary harness also returned 404 for its requested Inter font files, so this retry provides no typography evidence. |
| Compact web layout with bundled fonts | Windows, in-app browser, 320 × 900 CSS px viewport | The temporary harness served all three bundled Inter font files successfully. Inspected Overview and Archive, typed `river` in search and opened the matching note with Down and Enter, then archived it. Tab entered the archive grid and Down and Right exposed the Words cell value 18. The document scroll width equaled the 320 px viewport. This uses viewport emulation, and actual browser zoom remains a separate check. |
| Workspace compilation | Windows, `cargo check --workspace --all-targets --target-dir target/fluent-headless-check` | Passed after the Fluent motion, launch handoff and fixture changes. The compiler reported existing vendor and framework warnings and one incremental-cache finalization access warning. |
| WebAssembly compilation | `cargo check-wasm` and `cargo check -p hobel-fluent --example gallery --target wasm32-unknown-unknown` | Both passed. The gallery was checked again after adding page and selection motion presets. |
| Core and Kit package regression | Windows, optimized test profile | The combined run reported 5,741 passing core library tests, 21 failures and 16 ignored. The failures included the renamed launch-protocol header, four stale text fixtures and a reproduced renderer comparison. The renderer test found a maximum CPU/GPU channel difference of 2 against its threshold of 1. The seven standalone launch framing tests now pass. Kit's 459 integration tests passed with four ignored. The 51 accessibility tests passed on rerun after reviewed snapshot updates, and the corrected ListView example compiled against the built libraries. |
| Launch handoff and link regressions | Windows, optimized Hobel library and test binaries | A two-process `single_instance` probe using a unique test identifier passed. The first process claimed the named pipe, the second sent its launch and returned as a non-owner, and the first exited cleanly. All three corrected link tests passed in the rebuilt core test binary. |
| Focused core regression rerun | Windows, optimized Cargo test profile | All 37 selected tests passed, including Windows pipe framing, malformed and slow clients, iOS marked-text composition and all three corrected link fixtures. The separate CPU/GPU image comparison remains a failing core regression on this host. |
| Fluent and Kit package rerun | Windows, `cargo test -p hobel-fluent -p hobel-kit --target-dir target/fluent-checks --no-fail-fast` | Passed. All Fluent suites passed, as did 405 Kit library tests, 51 accessibility tests, 459 integration tests and 205 Kit doctests. Four integration tests were ignored. |

In the native Archive replay, UI Automation reported Archive summary as a Table and Archived notes as a DataGrid. The Words cell exposed zero-based coordinates `[0, 1]` through GridItem. The baseline row exposed no SelectionItem pattern. With the updated adapter, the [selection replay](archive-grid-selection.json) reported `IsSelected=true` for the row and returned that row from the grid's Selection pattern. After Escape it reported `IsSelected=false` and an empty grid selection. The read-only summary row exposed no SelectionItem pattern in either state. The subsequent Speech Recap run verified both sort directions, selection and clearing.

Native header association: a Windows UI Automation client inspected the rebuilt debug gallery at both archive sort marks. Archive summary exposed Table headers Collection and Notes; its Archive and 1 cells returned Collection and Notes respectively through TableItem. Archived notes exposed Note and Words; its Spring route sketch and 7 cells returned Note and Words respectively. A separate native UIA regression using a small test window verified both Table and TableItem for static and interactive tables. Two adapter unit tests covered spans, unindexed and nested headers, logical coordinates and remounted rows after column positions changed. The standalone adapter tests used an isolated source copy and the workspace lockfile because the published adapter lockfile requires a winit version unavailable in the local cache. The native regression also verified row-header enumeration, the row-header relationship for a grid cell, and the table orientation property. The current Kit table integration selection passed 39 tests with two benchmarks ignored, including sorting, selection and virtual remount. This verifies UIA provider results, not Narrator speech.

The [sort replay](archive-grid-sort.json) ran in a native Windows window using the Archive scene. At the `sort-first` mark, UI Automation exposed the Words node with control type DataItem, ARIA role `columnheader` and ARIA property `sort=ascending`. At `sort-second` the same node exposed `sort=descending`. Reproduce with `cargo run -p hobel-fluent --profile perf --features hobel/tooling --example gallery -- --scene archive --theme dark --window-script .project/plans/0015-fluent-follow-up/evidence/archive-grid-sort.json` and inspect the Words element's UI Automation ARIA role and properties at the two marks. This verifies the provider values. The subsequent foreground speech check is recorded above.

A separate optimized build was initially launched without the tooling feature. It opened the normal Overview screen and ignored the replay and scene arguments, so its missing script marks do not indicate a startup failure and do not provide archive verification. The debug build above included tooling through debug assertions.

## CPU/GPU image reference

On Windows, the former image test reproduced with Intel DX12: 1,020 of 6,144 pixels differed, no channel differed by more than two levels, and the maximum was two. With the precompiled shader disabled it produced the same result. WARP produced 40 different pixels with maximum one. A standalone probe using the same image fixture found all 32 two-level pixels in the translucent image; making that image opaque or replacing its texels with black and white removed those two-level differences. At pixel (33, 8), CPU red was 177 and GPU red was 179; the independent ideal rounds to 178.

A separate f64 reference checked every pixel, including the rounded corners and fractional crop. Both the CPU and each GPU result stayed within one byte per channel of the reference on Intel and WARP. A mutation of the same channel in both outputs was rejected. This is a standalone probe using the public image draw path; the focused Cargo test using the current fixture remains to be run. The new test retains the per-renderer one-byte oracle and therefore allows an at-most-two-byte cross-renderer difference only when both outputs separately satisfy that bound. Direct3D's [conversion and blending precision specification](https://microsoft.github.io/DirectX-Specs/d3d/archive/D3D11_3_FunctionalSpec.htm) explains why sRGB decoding and fixed-point blending need not make identical rounding choices.

The Linux integration run on 2026-12-12 passed `render::cpu_boot::shade::tests::valid_image_matches_independent_reference` with strict paint checks enabled. The test ran with the default GPU backend. The Windows probe above used captured output; a native Cargo run on Intel DX12 and WARP remains open.

To reproduce the current fixture on the default adapter and then WARP on Windows:

```powershell
$previousFluentGpuLog = $env:HOBEL_GPU_LOG
$previousFluentAdapter = $env:WGPU_ADAPTER_NAME
try {
    $env:HOBEL_GPU_LOG = '1'
    $env:WGPU_ADAPTER_NAME = $null
    cargo test -p hobel --lib valid_image_matches_independent_reference -- --nocapture
    $env:WGPU_ADAPTER_NAME = 'Microsoft Basic Render Driver'
    cargo test -p hobel --lib valid_image_matches_independent_reference -- --nocapture
} finally {
    $env:WGPU_ADAPTER_NAME = $previousFluentAdapter
    $env:HOBEL_GPU_LOG = $previousFluentGpuLog
}
```

## Native title-bar search

The current Windows gallery replay typed `river` in a 1240 × 800 logical-point window, then moved the same window to 360 × 640 logical points on the three available displays at 120, 96 and 96 DPI. UI Automation kept the query, ComboBox, Matching notes list and River walk observations list item throughout. Native hit tests returned client for the field, caption for free space beside it in the wide window, and the maximize and close codes for the corresponding buttons. Native maximize and restore commands passed. The physical drag and Snap Layouts replay stopped when Windows rejected pointer movement on the isolated desktop. Both need a foreground Windows session to rerun on this build.

Narrator was off before the run. Windows Settings did not expose its window on this desktop, and the keyboard shortcut did not start Narrator. Its process was absent afterward. The current replay therefore confirms UI Automation only. The remaining spoken check is to use Narrator Speech Recap on the current gallery after selecting a search result and after selecting and clearing the archive row.
| Popover motion | Run the [normal](../../../../scripts/motion-audit/scenarios/fluent-popover.json) and [reduced](../../../../scripts/motion-audit/scenarios/fluent-popover-reduced.json) scenarios with the performance profile, then analyze each trace with its script and `--fail`. | Both traces passed after effect warmup, with zero findings over 336 frames each. Before warmup, normal motion reported a first-open hitch at frame 52. The trace's `cpu_ms` field measures elapsed frame time, which can include waiting. |

A second normal-motion replay, while a Rust build was active, again peaked on frame 52 (3,592.6 ms). That frame carries the first Export details press. Build contention also raised the rest of the frame times, so this run confirms the location of the spike. Use a `hobel/frame-profile` build with `HOBEL_FRAME_LOG` and repeat with other builds idle to identify the stage responsible.

The `--profile perf --features hobel/frame-profile` replay measured 1,390.9 ms on that first open. Of that, 4.1 ms went to runtime update and 1,386.8 ms to encoding and submission. The frame used 1,309.4 ms of thread CPU time. The normal-motion animation median was 1.29 ms. The frame log identifies the rendering stage, and a narrower trace is needed to attribute the cost within that stage.

Opening the modal drawer first moved the hitch to the drawer's opening frame. The drawer took 635.6 ms, including 632.9 ms to encode and submit. The subsequent popover opening took 4.4 ms total. Both controls fade an isolated layer. This identifies a first-use cost shared by the overlays and gives a way to test Hobel's isolation pipeline warmup while retaining the fade.

The gallery opts into isolation pipeline warmup. A Windows dark-mode native replay opened Export details five seconds after the first frame and closed it two seconds later. Both builds reached the final replay mark. The cold baseline opening frame took 497.1 ms, with 494.1 ms in encoding. With warmup, the opening frame took 5.3 ms, with 0.75 ms in encoding. This is one before-and-after pair.

After headless capture began honoring the same opt-in, both Windows `perf` traces passed `analyze.py --script <scenario> --fail <trace>` with zero findings over 336 frames each. Each trace had zero frames over the 8.33 ms budget after frame one. The normal trace had 165 animating frames and a 7.33 ms p99. The reduced trace had 74 animating frames and a 4.73 ms p99. Its scenario marks overlay mounts and removals as instant. The runner completes effect compilation during setup, so these frame numbers exclude warmup.

A separate visual replay at scale 1 captured a crop every ten frames (`--fps 120 --frames 181 --every 10 --crop 320,240,320,160 --strip <output>`). The normal-motion samples show the first interrupted entrance and exit at intermediate opacity, then a second entrance that settles to the opaque popover. The reduced-motion samples show a fully visible popover on the first sampled open frame and a clear background on the next sampled frame after Escape and after Got it. These strips are visual evidence, independent of the timing run.

The [drawer](../../../../scripts/motion-audit/scenarios/fluent-drawer.json) and [loading](../../../../scripts/motion-audit/scenarios/fluent-loading.json) traces reported timing findings while Rust builds were still running. The 312-frame drawer run had one animating frame over budget at 8.7 ms. The 624-frame loading run had 19 animating frames over budget and peaked at 41.5 ms. Neither trace reported a transition or response finding. Retest on an idle host before attributing either result to the gallery.

With compilation idle and the core test executable still active, the drawer passed with zero findings. The loading replay reported three over-budget animating frames, peaking at 17.8 ms on the first Prepare summary press (frame 52). A subsequent run with `HOBEL_FRAME_LOG` measured that frame at 32.27 ms elapsed, including 29.14 ms in encoding and submission, with 8.08 ms of thread CPU across the frame. The remaining spike is concentrated in elapsed rendering time. All 405 Kit library tests and 30 Fluent component, picker, rating, label, editable-choice and identity tests passed in separately executed Windows binaries.

A native Windows `perf` replay selected the loading scene, clicked Prepare summary at 5 s and Simulate unavailable at 9 s, and reached its final mark at 11 s. The first click's release frame took 38.83 ms elapsed, including 16.93 ms in encoding. The later click's release frame took 5.45 ms elapsed. The comparison was made while a Rust test build was active. This confirms a first-interaction spike can occur during native presentation as well as headless capture. The Kit accessibility suite passed all 51 tests on a clean comparison against the reviewed announcer-key and grid-selection snapshots.

A follow-up headless replay invoked Prepare summary twice at 0.35 s and 3.25 s. The first input frame took 34.42 ms elapsed with 31.08 ms in encoding and submission. The second took 6.23 ms elapsed with 2.94 ms in encoding and submission. Runtime update was 3.35 and 3.29 ms respectively. The repeated action isolates the excess to first-use rendering work under these conditions. The specific GPU resource has yet to be identified.

The loading demo now resolves its progress and result transitions through the Fluent motion policy. The current gallery sources passed all 31 tests when built against the already-compiled Windows test dependencies. The reduced-motion test verifies the placeholder reaches the containing region's opacity on the first frame, the old result leaves immediately, the spinner and skeleton stay still, and completion and failure still announce. The optimized loading replay after this change still found one timing issue, peaking at 25.9 ms on frame 52. No interaction or transition findings were reported.

The focused Cargo gallery test passed after rebuilding Hobel. With Rust compilation idle, the current optimized loading replay passed once with zero findings across 624 frames and a 3.18 ms p99. A subsequent sequential comparison on the same host found three over-budget animating frames in the prior binary and one in the current binary. The first request took 11.0 ms before and 8.5 ms after. The remaining timing finding is intermittent.

Two controls narrowed the investigation. At 1,280 × 1,600 points and scale 1, the first request took 11.90 ms with no preceding overlay and 8.91 ms after opening and dismissing an export popover. In a separate experiment, mounting the progress indicator immediately still produced a first-request hitch in all three trials and added abrupt-transition findings. That experiment was reverted. The shipped code retains the normal-motion progress fade and the reduced-motion immediate transition.

With compilation idle, three alternating runs of each optimized binary measured the first loading input frame at 9.90, 5.84 and 6.85 ms before the loading-motion change, and 7.83, 6.23 and 8.95 ms after it. Medians were 6.85 and 7.83 ms. The audit reported one over-budget frame in one run of each binary and no findings in the other four runs. This small sample shows a variable first-use cost and does not establish a speedup. It measures headless frame elapsed time and excludes physical presentation.

The gallery test toggles reduced motion while Export details is entering. Before the fix the popover was still at 0.146 opacity on the next frame. The updated runtime completed the entrance on that frame, restored focus on dismissal, and reopened at full opacity. All 31 gallery tests and 71 motion tests passed. One motion benchmark was skipped. The motion unit test also verified that finishing presence does not stop an independent opacity animation.
