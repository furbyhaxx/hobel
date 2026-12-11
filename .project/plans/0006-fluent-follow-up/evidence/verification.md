# Fluent follow-up verification

| Scenario | Host and settings | Result |
| --- | --- | --- |
| Existing native walkthrough | Windows, dark, debug gallery | The first launch drew its first frame after the replay's 10-second startup limit. A second launch of the same binary reached Overview, Notebook, detail, Preferences and search, and emitted `hobel-script-done 24 24.001`. These marks verify that the native replay ran. Visual comparison and spoken output require their own checks. |
| Priority fitting | Windows, standalone Rust unit tests | Both tests passed. They cover exact fit, trigger space, priority and pinned groups, and zero-width fallback. The mounted focus and resize scenarios remain separate checks. |
| Read-only table | Windows, Kit integration runtime | The focused test passed. It checks table and cell roles, logical coordinates, and suppression of sort, row activation and selection. |
| Existing gallery regression suite | Windows, gallery integration runtime | 21 tests passed, including archive grid sorting and activation, split action dispatch, responsive breadcrumbs, search resizing, IME, and Escape behavior. A new TagGroup focus test was added after that run. |
| Fluent package tests | Windows, optimized test profile | 53 tests passed across library and integration tests. They include the migrated TagPicker dismissal path, scoped color resolution, stale search response filtering, and command overflow. This run preceded the shared motion changes. |
| Gallery and focused component tests with motion policy | Windows, optimized test profile | 22 gallery tests and 8 focused tests passed. These include keyboard focus recovery after removing tags, reduced-motion policy for all transition roles, and modal and nested-flyout dismissal. The gallery run preceded the cell-navigation assertion. |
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

## Accessibility matrix

The runtime tests inspect names, roles, values and focus from the same view code the desktop uses. Record spoken Windows results separately from the accessibility tree.

| Scenario | Reproduction and expected result | Evidence |
| --- | --- | --- |
| Grid | In Archive, Tab into the grid. Use Left and Right to read the two cells, Up and Down to change rows, and Enter to open the current note. Sort both directions and repeat with an empty archive. The grid exposes grid cells and their logical positions. | Native replay and runtime active-cell assertion passed. Narrator, empty state and narrow horizontal reveal still need coverage. |
| Button and command menus | In Menus and windows, Tab to each split segment. Run the default action, open its alternate menu, Escape and reopen, then select an alternate command. Reduce the width and verify hidden commands retain their labels and state. | Gallery split action and Kit/Fluent command tests passed. A resize with focus on a migrating action and spoken menu announcements are pending. |
| Breadcrumb | Open a note from Notebook and narrow the window. Open More locations, dismiss with Escape, and use the menu to return to Notebook. | Compact runtime tests passed for focus restoration and navigation. Verify long localized names and spoken current location on Windows. |
| Search | Type into the title-bar search while resizing, choose with arrows and Enter, dismiss with Escape, and check IME confirmation before selection. In Pickers, repeat using only Search field notes at 200% text. | The 390 × 870 runtime test at 200% text passed for the in-content search after revealing it in the viewport. It checked the 68-point field height, focus, query separation and note activation. A separate 200% title-bar test exercises moving the search below the Windows caption band without remounting. |
| Tags | In Pickers, remove a focused filter with Delete and the last filter with Backspace. Check the next focus, then use Reset filters. In TagPicker, Backspace in a nonempty editor edits the query. | TagGroup focus recovery and the existing picker dismissal tests passed. Live removal speech is pending. |
| Window appearance | Compare light, dark, and Windows contrast. Change the system accent while a locally themed popover is open, then restore it. Move between 100% and 150% displays while checking caption hit bounds. | The contrast token tests and mounted local popover test passed. The earlier [Windows assistive technology and DPI evidence](../../0004-fluent-ui/evidence/running/results.md#foreground-windows-verification) is baseline only. Repeat these host checks for the new surfaces. |
| Browser reflow | At 400% zoom, compare a 320 CSS px effective viewport. Tab through search and overflow, and verify that wide data scrolls inside the grid. | `cargo check -p hobel-fluent --lib --target wasm32-unknown-unknown` passed. The gallery compilation and interactive browser run remain separate checks. |
