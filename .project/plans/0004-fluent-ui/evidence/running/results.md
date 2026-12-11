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
## Native window follow-up

The Windows 11 host exposed displays at 96 and 120 DPI. The replay moved and resized one Field Notes window from 1240 × 800 at 96 DPI to 450 × 800 at 120 DPI, then returned to 360 × 640 at 96 DPI. The compact client is 360 × 640 logical points at both scales. UI Automation exposed `river` as the ComboBox value and retained the matching List and ListItem throughout the move.

| State | Measured client and DPI | Checks | Capture |
| --- | --- | --- | --- |
| Search moved to the second display | 450 × 800 at 120 DPI | The popup follows the field and Preferences remains behind it. Search and Menu hit as client controls. | [Inspected](windows-dpi.png) |
| Search returned to the first display | 360 × 640 at 96 DPI | Query, result and focused input appearance persist. Menu, search and host caption controls fit without overlap. | [Inspected](windows-dpi.png) |
| Search with the gallery’s Desert override | 450 × 800 at 120 DPI | The opaque palette keeps the search underline, selected result and outlines visible. | [Inspected](windows-dpi.png) |
| Menu and search by keyboard | 360 × 640 at 96 DPI and 450 × 800 at 120 DPI | Tab focuses Menu. Enter opens navigation, Escape closes it, Tab moves to search, and Down and Enter open the matched note. | [Inspected](windows-titlebar-keyboard.png) |

Win32 returned `HTMAXBUTTON` for maximize, `HTCAPTION` for the free title band and `HTCLIENT` for search. The compact Menu also returned `HTCLIENT`. At both DPIs, a non-client double-click message to the free band maximized the window and `SC_RESTORE` restored it. A Mica request set DWM's backdrop to main window (2). Client captures on the isolated desktop showed solid dark and light canvases and neutral caption glyphs. [Snap Layouts hit-test requirements](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-snap-layout-menu)

### Foreground Windows verification

| State | Measured client and DPI | Checks | Capture |
| --- | --- | --- | --- |
| Compact search moved between displays | 540 × 960 at 144 DPI, then 360 × 640 at 96 DPI | The same active window kept the query, result list and selected suggestion. The real pointer focused search and the maximize target remained a non-client hit. | [Inspected](windows-150.png) |
| Native Snap Layouts and caption controls | 1000 × 660 logical points at 96 and 144 DPI | Maximize hover opened Snap Layouts and Win+Z showed numbered zones at both scales. At 96 DPI the chosen left-half zone resized Field Notes to 1718 × 1391 client pixels. Drag, double-click, maximize and restore passed at both scales. | [Inspected](windows-snap-and-menu.png) |
| Native system menu | 96 and 144 DPI | PowerToys Run received the global Alt+Space shortcut. With Alt+Space routed to Field Notes at 96 DPI, its Win32 system menu opened. At 144 DPI the native menu command opened the same menu. | [Inspected](windows-snap-and-menu.png) |
| Active and inactive title bar, Windows appearance changes | 1100 × 720 at 96 DPI | Windows reported Mica as backdrop type 2. With effects enabled, switching to the other gallery window changed the canvas from the Mica sample `#1F2020` to solid `#202020`. [Current caption interaction colors](#caption-button-states). Returning to Field Notes restored the active appearance. Turning Windows transparency off restored the solid canvas. Applying the Windows Desert theme produced a solid `#FFFAEF` canvas and charcoal caption glyphs. | [Inspected](windows-mica.png) |
| Windows Narrator | 360 × 640 at 96 DPI | Speech Recap included Menu as a collapsed button, Search notes as a combo box with a popup, Suggestions available, and River walk observations as the selected item, 1 of 1. | [Inspected](windows-narrator.png) |

The display was restored to 125%, contrast to None, transparency effects to Off, and Narrator to Off. Field Notes used its existing focus handler for the active, inactive and reactivated captures. [Snap Layouts requirements](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-snap-layout-menu) · [Narrator Speech Recap](https://support.microsoft.com/en-gb/accessibility/windows/narrator/appendix-b-narrator-keyboard-commands-and-touch-gestures)

### Live accent and gallery announcements

Windows Settings switched from Navy blue to Yellow gold while Field Notes stayed open. The applied palette changed immediately while `UISettings` continued to return the blue brush. Hobel now reads the applied palette on its settings worker when Windows broadcasts an appearance change. The foreground New note button repainted from `#40BDFF` to `#FFD52A`. The hovered maximize background changed from blue to gold. The original accent mode and both stored color values matched after restoration. [Accent captures](windows-accent.png)

The real Windows Night sky theme produced a black canvas with yellow outlines and lavender selection. With Narrator active, the Route summary exhibit spoke “Finding notes for the route summary” and “Route summary ready” once each. Explicit Hobel announcements now use a dedicated Windows UI Automation notification. The gallery checked the spoken result through Narrator Speech Recap after the native replay. [Night sky and speech capture](windows-loading-narrator.png) · [Windows notification API](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcoreapi/nf-uiautomationcoreapi-uiaraisenotificationevent)

### Caption button states

Hobel paints the Windows caption controls using state colors from the app theme. Field Notes uses neutral glyphs and a clear background at rest. Minimize, maximize and restore use the Windows accent on hover and a deeper fill while pressed. Close uses the Windows close red. Caption colors follow the selected system contrast palette when one is active. [Microsoft title-bar color guidance](https://learn.microsoft.com/windows/apps/develop/title-bar)

| Appearance | Measured at 96 DPI | Capture |
| --- | --- | --- |
| Dark | Resting glyphs are neutral. Minimize, maximize and restore hover use `#136AB1` with white glyphs. Close hover uses `#C42B1C`. The pressed fill is darker, and an inactive window uses dimmer neutral glyphs. | [Inspected](windows-caption-states.png) |
| Light | Resting glyphs are dark. Minimize and maximize hover use `#0055A1`, while close uses `#C42B1C`. | [Inspected](windows-caption-states.png) |
| Desert contrast | Caption hover uses the contrast palette's highlight `#903909` with its paired foreground. | [Inspected](windows-caption-states.png) |

### Window frame measurements

Three native `--profile perf` processes each opened Notebook, returned to Overview and opened Notebook again. The values below are medians of the three runs. The range includes all three maximums and the table measures from draw entry through the present call.

| Operation | Median frame wall time | Peak frame wall time across runs | Median frame CPU |
| --- | --- | --- | --- |
| First Notebook transition | 1.54 ms | 7.34–8.10 ms | 1.53 ms |
| Repeat Notebook transition | 1.51 ms | 2.93–3.40 ms | 1.48 ms |

The slowest first-transition frame in each run followed the click at about 0.89 seconds. Encoding and submit together accounted for 4.78–5.59 ms on those frames. A three-second idle interval recorded zero drawn frames in all three runs. These timings measure submission on an isolated Windows desktop with a real swapchain. Physical display scanout requires a foreground measurement.

Replay the same actions and close the window after `idle-end` so the buffered frame log flushes.

```powershell
$env:HOBEL_FRAME_LOG = 'target/field-notes-frames.jsonl'
cargo run --profile perf -p hobel-fluent --features hobel/tooling,hobel/frame-profile --example gallery -- --theme dark --window-script .project/plans/0004-fluent-ui/evidence/running/first-transition.json
```

Replay the compact keyboard states at a 360 × 640 logical client size.

```powershell
cargo run --profile perf -p hobel-fluent --features hobel/tooling,hobel/frame-profile --example gallery -- --theme dark --size 360x640 --window-script .project/plans/0004-fluent-ui/evidence/running/compact-keys.json
```

## Reproduce

Run `cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0004-fluent-ui/evidence/native-walkthrough.json` for the native sequence. The script prints a mark for each settled review state. Set the client area to 1502 × 950 logical points for the desktop comparison.

For the deterministic search image, run `cargo run -p hobel-fluent --example gallery -- --scene preferences --size 1502x950 --scale 1 --theme dark --settle --script .project/plans/0004-fluent-ui/evidence/search-repro.json --frames 50 --snap search.png`.
