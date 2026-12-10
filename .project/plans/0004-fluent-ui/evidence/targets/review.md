# Field Notes target frames

**Approved on December 10, 2026.** The two-column Overview is the implementation target for the Hobel showcase. Open [the frame source](frames.html) locally or inspect the PNGs below. The private comparison board pairs each supplied Windows image with its target at original resolution. A fresh, window-only capture of Windows Settings on the same desktop confirmed the printer-list hierarchy, spacing and control alignment. The public branch contains Field Notes imagery and synthetic content.

## Choose the Overview

The proposed [two-column Overview](overview.png) puts recent notes on the left and both collections on the right. All four groups are visible at desktop size. At [330 points](compact.png) the recent notes come first, so returning users can reopen a note immediately. The [collections-first alternative](stacked.png) leads with Notebook and Archive and uses stacked sections throughout. It gives collection browsing priority and moves reading controls and workspace links farther down. That choice makes the biggest difference in the [compact alternative](stacked-compact.png), where opening a collection takes one tap while recent notes begin below the fold.

Use the approved two-column version for implementation. Both directions use the same stacked list, editor and preferences layouts. Use the same three active notes and one archived note in the native implementation so reviewers can compare the resulting content directly.

## Review by state

| Supplied Windows reference | Field Notes frame | What to inspect |
| --- | --- | --- |
| 1 · Settings Home | [Overview](overview.png) | Heading starts at x397 against about x400 in Settings. The first cards begin at y209 against y206. The note collections use original contour maps. The shorter note workspace leaves more open space below its four groups. |
| 2 · Home with hover | [First recent note hovered](hover.png) | Only the first full row changes fill. Its text, icon, arrow and neighboring rows keep their positions. Mint is reserved for selection and controls. |
| 3 · Printers & scanners | [Notebook with hover](notebook.png) | A leading New note command precedes repeatable note rows. A chevron opens the item. A separate group controls list density and links to Archive. |
| 4 · Printer detail | [Note detail](detail.png) | Notebook stays selected and the breadcrumb names the current note. Archive is the contextual command. The main surface contains editable title and body fields. |
| 5 · Windows Update | [Expanded preferences](preferences.png) | Row groups separate notebook, editor, appearance and workspace. Session details are expanded. Reset is disabled while both reading preferences have their default values. |
| 6 · Windows Update with search | [Anchored search](search.png) | The input, caret, accent edge, first active result and keyboard hint form one overlay. Preferences and its expanded section stay mounted. |
| Additional states | [Light preferences](light.png), [Archive](archive.png), [Components](components.png) | The hierarchy survives the light palette. Archive reflects the actual one-note collection. The gallery previews controls with real app actions. |

## Role and geometry sheet

All dimensions refer to logical pixels at 1×. Desktop frames are 1502×950. References are 1502×949. Each side of a comparison uses the same scale. Compact frames are 330×640. Render measurements showed zero horizontal overflow across all twelve frames.

| Role | Dark | Light | Forced-colors role for the Hobel implementation |
| --- | --- | --- | --- |
| Foundation / raised row | `#202020` / `#2B2B2B` | `#F3F3F3` / `#FDFDFD` | Window background for both, with a system foreground boundary |
| Hover / pressed | `#333333` / `#292929` | `#F6F6F6` / `#EDEDED` | Highlight with paired highlight text for active fill |
| Selected navigation / indicator | `#303030` / `#79D7C1` | `#E6E6E6` / `#006C59` | Highlight / highlight text, retain the inset selection marker |
| Divider / control edge | `#202020` / `#525252` | `#E7E7E7` / `#C5C5C5` | System control border |
| Primary / secondary / disabled text | `#FAFAFA` / `#C6C6C6` / `#969696` | `#191919` / `#515151` / `#666666` | Window text / window text / gray text |
| Accent / text on accent | `#79D7C1` / `#102D28` | `#006C59` / white | Highlight / highlight text |
| Focus / overlay | white / `#2C2C2C` | `#141414` / `#FAFAFA` | Window text focus outline / window surface with visible border |

- **Shell.** 48-point title band. Search is 480×34, centered at x751. The selected nav row is 268×36 with a 3×16 marker. The 1000-point body starts at x397. At 330, Menu has a visible label, the search input moves below the title band and the main region scrolls as one column. The target models the Windows caption area. Hobel supplies the real platform reservations, drag hit testing and caption actions.
- **Hierarchy.** Segoe UI Variable with Segoe UI fallback. Page headings use 28/36 semibold, card headings 20/28 semibold, identity titles 18/26 semibold, group labels 14/20 semibold, rows 14/20 regular and supporting labels 12/17 regular.
- **Spacing and surfaces.** Use 4 points between nav rows, 6 between separate list rows, 8 between cards or columns, 12 within compact controls, 16 around pane and page actions, 24 inside desktop cards and 32 before new groups. Ordinary rows have a 66-point minimum and grow for wrapped text. Cards have an 8-point radius. Separate rows and input edges use 4–5. Keep elevation for the search overlay.
- **Information and controls.** Counts, map art, app theme and storage readouts are static. Note and collection rows, breadcrumbs and navigation items are links. A compound row with a switch or button exposes one action target for that control. Archive and Restore are complementary note commands. Session details toggles disclosure. Reset becomes available when a reading preference changes. Back uses route history. Minimize, maximize/restore and close belong to the host.
- **Search and empty states.** Typing filters note titles and bodies across both collections. Arrows change the active suggestion, Enter opens it and Escape dismisses the overlay while preserving the underlying route and scroll position. A query with no match shows an inline empty message. Empty Notebook offers New note. Empty Archive explains how archived notes appear. New notes focus the title and display an empty body. Note editing and search operate on session data without a network loading state.

## Evidence boundary

Each PNG was rendered from the same local design source and inspected. The six private comparisons were checked for pixel-for-pixel identity against both input images. These results cover visual hierarchy, geometry and scroll width. Native controls, interaction, contrast-theme rendering, keyboard behavior and compositor integration remain acceptance gates for the Hobel implementation.
