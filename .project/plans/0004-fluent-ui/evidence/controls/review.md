# Windows control review

Field Notes ran in a 1502 × 950 Windows client area at 96 DPI using the user's current accent. Its second native window measured 480 × 400. The input sequence and navigation use the same executable and event handlers as the interactive app.

## Reference comparison

The focused filter in the supplied Windows 11 Settings Fonts page measures about 280 × 32 pixels and has a trailing search glyph. At the center of the lower edge, Settings and the [running icon filter](empty-focus.png) both show two solid rows of `#40BDFF`. The dark field uses the sampled `#1F1F1F` fill, `#303030` stroke and `#969696` placeholder. The live focused filter also shows Hobel’s two-pixel caret at 96 DPI. The caret in the supplied capture is one pixel wide. Field Notes places the filter on a card. The [editor capture](editor.png) shows the brighter, hovered Notebook ancestor, a neutral current-page title, and the same lower focus edge on the active title field. Field Notes uses this treatment for pointer and keyboard editing.

The [approved two-column Overview](../targets/overview.png) and [current Windows Overview](../running/windows-overview.png) use the same page structure and centered title-bar search. The updated window uses the accent for selection indicators and switches. Navigation changes from Regular to Filled for the current page. The maximize glyph in the inactive Overview capture samples neutral `#C6C6C6`. The active scratchpad’s maximize glyph samples `#40BDFF`.

## Selection controls and button hover

The [selection page](selection.png) and [picker fields](picker-fields.png) were captured from the Windows gallery at 1502 × 950 and 96 DPI. The [two button crops](button-hover.png) show the same secondary button before and after moving the pointer over its label. Its interior changed from `#383838` to `#45494D`. The two full-window frames differed only within that button’s 120 × 32 rectangle.

On this system the checkbox background, selected radio face and slider center each sampled `#40BDFF`. The radio uses a 16-point circle in both states, a five-point center on selection and a one-point inset outline at rest. The effective accent comes from the window. The tests exercise the hand cursor over a labeled control, select a progress unit from the dropdown, enter a fuzzy query and open the matching note with Enter.

Replay these three captures with `cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0004-fluent-ui/evidence/controls/selection-walkthrough.json`.

## What to try

| In Components | Interaction and running Windows capture |
| --- | --- |
| Selection and range | Include archived notes, change the sort order, then drag the slider to update the progress bar. [Inputs](inputs.png) |
| Trees and dates | Expand a folder or select a leaf in the field guide. Edit a date segment or open the calendar and select a day. [Selected leaf and open calendar](calendar.png) |
| Menus and windows | Right-click Notebook for its commands. The dialog opens a new editable note on confirmation and supports Escape. [Context menu](menu.png) · [Modal dialog](dialog.png) |
| Menus and windows | Hover or focus Open scratchpad for help, then activate it. Each scratchpad has its own edit model and window caption. [Tooltip](tooltip.png) · [Second window](scratchpad.png) |
| Icon catalog | Choose Regular or Filled, search by name and use Previous or Next. The catalog includes size-specific and localized glyph variants. [Filtered Filled icons](icons.png) |

Windows supplies the accent brushes for light and dark appearances. The main window and scratchpad opt into accent-colored active caption glyphs. Hobel handles the actual minimize, maximize, restore and close targets and their hover and pressed states. The application's accent choice for active captions is distinct from the Windows personalization option to color the entire title-bar background. [Microsoft Windows color guidance](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/color)

The live Flutter gallery and package informed which component families to expose. Hobel uses its own tree, menu, focus, window and calendar implementations. The two bundled icon fonts and lookup maps come directly from Microsoft. [Flutter gallery](https://bdlukaa.github.io/fluent_ui/) · [Package](https://pub.dev/packages/fluent_ui) · [Package source](https://github.com/bdlukaa/fluent_ui) · [Pinned icon upstream](../../../../../crates/hobel-fluent/assets/icons/README.md)

## Reproduce

Run the native input sequence at the desktop dimensions above. The gallery prints a mark for each captured state.

```sh
cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0004-fluent-ui/evidence/controls/walkthrough.json
```

The renderer regression verified the bottom-edge clip at scale factors 1, 1.5 and 2. A further 57 Hobel tests matching accent, focus-ring or title-bar behavior passed. Native hit testing returned 9 over maximize, 2 over free title-bar space and 1 over search. The window maximized and restored, and Windows UI Automation exposed search as a ComboBox with List and ListItem results.

The component and gallery tests exercise changes to a mounted accent, contrast precedence, selecting a leaf and a calendar day, paging and filtering icon variants, context commands, and opening, dismissing and accepting a modal. The native run separately verified that the scratchpad has its own window handle in the gallery process. Windows UI Automation set its text and read the same value back. A live global Windows accent change, Narrator speech and the new exhibits on other operating systems still need hands-on verification.
