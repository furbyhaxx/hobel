# Field Notes implementation review

The [comparison board](index.html) pairs ten approved frames with the implemented showcase. Overview, Notebook, the note editor, Preferences and search were captured directly from the Windows client area at 1502 × 950 and 96 DPI. The same live window was then resized to 330 × 640 with its search field focused. All remaining board images come from the gallery executable's GPU snapshot path.

The [current control review](../controls/review.md) shows the focused-field measurement, component interactions and secondary native window. This board also uses the updated gallery.

## Design comparison

| Feature | Approved frame | Running Field Notes |
| --- | --- | --- |
| Desktop search | Centered at x751, 480 × 34 | x511, y7, 480 × 34. The suggestion surface starts at x511, y41, also 480 wide. |
| Overview body | Left edge x397, width 1000, two columns with an 8-point gutter | Same body edge and width. The first note row measures 545.6 × 66. The first card starts at y208, one pixel above the target. |
| Surfaces | Canvas `#202020`, card `#2B2B2B` | Both solid colors match in the Windows capture. The native controls, navigation indicator and focused search field follow the Windows accent. Headless renders use Hobel’s headless accent. |
| Selected navigation | 268 × 36 | 260 × 36. The native gallery keeps 16-point padding on both sides of the pane. |
| Compact search | Separate band below the title, 302 points wide | x14, y48, 302 × 34. Menu and the app title fit beside Windows caption controls. The open result list follows its field during resize. |

The first visual pass exposed a truncated title at 330 points and an oversized workspace summary. The revised header gives the title the available space after moving search to its own band. The revised Overview shows a sentence-length preview in Recent notes and the longer note preview in Notebook. The sidebar uses Microsoft’s Regular and Filled Fluent System Icons. Focus, keyboard behavior and caption rendering come from the running framework. The desktop client-area capture excludes the outer DWM frame.

## Window and input checks

- Windows returned `HTMAXBUTTON` over maximize, `HTCAPTION` over unused title-band space and `HTCLIENT` over search. The same window maximized and restored. The compact search field also returned `HTCLIENT`.
- The [empty-result fixture](../search-empty.json) and [compact editor fixture](../compact-long-title.json) exercise an unmatched query and a long user-entered note title. Start them from the Preferences and Notebook scenes respectively.
- The [native walkthrough](../native-walkthrough.json) navigated through Notebook, its first note and Preferences, then entered “river”. The matched note appeared over the still-visible Preferences page. Windows UI Automation reported a named ComboBox, List and ListItem.
- With `--mica`, DWM returned system backdrop type 2 (main window). An idle three-second sample on this host recorded zero additional process CPU time at the Windows accounting resolution.
- Offscreen checks also exercised the 800-point rail, Desert contrast and a 1280 × 800 logical viewport at 150% scale. At 150% the search field remained centered at x640.
- Nine Fluent component tests and seven gallery interaction tests passed. They cover left/right caption reservations, RTL, dropdown geometry, input focus through resize, committed IME text, keyboard and pointer suggestion selection, clearing and dismissal, note creation, editing, archiving, restoring, disclosure and reset. The focused Hobel suites passed 48 title-bar tests and 108 tests matching “anchor”.
- Manual Narrator speech, the visible Snap flyout, cross-monitor DPI transitions, other desktop operating systems and a release-profile transition benchmark remain unverified. Windows UI Automation and native hit testing cover the programmatic parts of those interactions.

## Reproduce

Run `cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0004-fluent-ui/evidence/native-walkthrough.json` for the native sequence. The script prints a mark for each settled review state. Set the client area to 1502 × 950 logical points for the desktop comparison.

For the deterministic search image, run `cargo run -p hobel-fluent --example gallery -- --scene preferences --size 1502x950 --scale 1 --theme dark --settle --script .project/plans/0004-fluent-ui/evidence/search-repro.json --frames 50 --snap search.png`.
