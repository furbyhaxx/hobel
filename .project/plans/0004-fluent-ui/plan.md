---
document:
  type: "plan"
  id: "PLAN-0004"
  title: "Build a Windows Fluent showcase for Hobel"
  description: "Delivery slices and visual acceptance for a native-feeling Field Notes showcase and reusable Hobel Fluent controls."
  status: "published"
  revision: 24
  created_at: "2026-12-09T13:33:50+01:00"
  updated_at: "2026-12-11T07:43:09+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 24
      reason: "Use native Fluent caption interaction colors"
      changes: ["Documented neutral caption glyphs, accent hover and press fills, and Windows close red"]
---

# Build a Windows Fluent showcase for Hobel

## Outcome

Field Notes demonstrates how to build an original Windows desktop app with Fluent 2 in Hobel. At a glance, the window reads as one coherent desktop shell: app identity and search in the title bar, navigation that stays oriented across pages, dense but readable content, subtle surfaces, and controls whose affordances match their actions. The app retains real note creation, editing, search, archive, restore, and preferences. Demo data stays in session. The crate exposes the reusable pieces and Hobel owns native window behavior.

Use [the visual audit](evidence/visual-audit.md) alongside this plan. The six supplied Settings images are the primary visual references. Microsoft Learn and the community Flutter package support specific behavior and API decisions. Field Notes keeps its own information architecture, content, artwork, and visual identity. All captures or fixtures committed to Hobel use synthetic data and Hobel-owned visuals.

## Progress

- **Delivered** — Field Notes implements the approved Overview, Notebook, Archive, note editor, Preferences and Components pages. The Fluent shell uses the live window caption reservations and the search field keeps its editing identity when the layout changes.
- **Design review** — [Compare ten target and implementation states at their original sizes](evidence/running/index.html). Five desktop comparisons use captures of the actual Windows client area. The other states use the same gallery with Hobel’s offscreen GPU renderer.
- **Verification** — [Read the measured geometry, interaction results and remaining platform coverage](evidence/running/results.md). The native replay can be repeated with `cargo run -p hobel-fluent --example gallery -- --window-script .project/plans/0004-fluent-ui/evidence/native-walkthrough.json`.

## Control gallery and Windows accent

- [x] Resolve the Windows accent for each appearance on the settings worker. Verify that a mounted primary button responds to a changed palette. Use the accent on selection, input focus and minimize and maximize hover fills.
- [x] Match the focused list filter in the Windows Fonts reference. Use a 32-point field, subtle border, trailing search glyph and two-point lower focus stroke. Give breadcrumb ancestors distinct pointer, pressed and keyboard states.
- [x] Exercise the controls from the Components page. Select a tree row and calendar day, invoke a context command, confirm or dismiss a modal, open a tooltip and launch a second editable native window. Search and page through both Microsoft icon faces. Bind the selection and range samples to visible results.
- [x] Change the Windows accent while Field Notes stays open. The primary action and caption hover fill follow the applied color. Verify the Route summary live announcements under the Windows Night sky contrast theme. [Accent and gallery speech results](evidence/running/results.md#live-accent-and-gallery-announcements)

The [control review](evidence/controls/review.md) records the Windows captures, reference links and reproduction steps. [Caption button states](evidence/running/results.md#caption-button-states)

## Component coverage

The [crate inventory](../../../crates/hobel-fluent/README.md) lists the public components and gallery entry points.

For each family, exercise a real task in the gallery using pointer and keyboard. Inspect accessible names, values and focus order. Compare the light, dark and Windows contrast states, including focus and disabled states, with the relevant platform guidance. Capture the state transitions a developer needs to reproduce. [Fluent component catalog](https://fluent2.microsoft.design/components/web/react/) · [Accessibility](https://fluent2.microsoft.design/accessibility) · [Design handoffs](https://fluent2.microsoft.design/handoffs)

## Editable choices

- `EditableChoice` uses a Hobel text editor and Kit’s suggestion state for ComboBox, AutoSuggestBox and TagPicker. The app supplies a name, option IDs, and display labels. Enter commits the active option, Escape restores the committed text, and IME confirmation takes precedence over selection. [Combobox](https://fluent2.microsoft.design/components/web/react/core/combobox/usage) · [AutoSuggestBox](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/auto-suggest-box)
- **Pickers and fields** in Field Notes demonstrates fuzzy habitat lookup, free-text queries and individually removable observation tags. TagPicker filters out chosen IDs and Backspace removes the last tag when the input is empty. The title-bar search uses the same suggestion state with its own note results. [TagPicker](https://fluent2.microsoft.design/components/web/react/core/tagpicker/usage)
- The runtime tests cover duplicate labels, disabled options, no results, pointer dismissal, keyboard selection, virtualized scrolling, IME and tag removal. The accessible input controls the named listbox and identifies its active option. [Gallery captures](evidence/editable-choices.png)

## Form editors

- Fluent `Field` composes a persistent label, helper text and validation. Kit's `FieldBinding` applies the accessible name, description and required and invalid states to the editor. `InfoLabel` opens a Kit popover for supplemental help. [Field](https://fluent2.microsoft.design/components/web/react/core/field/usage) · [InfoLabel](https://fluent2.microsoft.design/components/web/react/core/infolabel/usage)
- `TextBox`, `TextArea`, `PasswordBox`, `NumberBox` and `SpinButton` use Kit editors and Fluent surface paint. Hobel and Kit provide opt-in paragraph breaks on Enter for multiline fields. Password reveal reuses Hobel Edit's secure model, returns focus and conceals on blur. Paste stays available in the password editor. IME composition is available in the standard editors and remains disabled in secure fields. [Input](https://fluent2.microsoft.design/components/web/react/core/input/usage) · [TextArea](https://fluent2.microsoft.design/components/web/react/core/textarea/usage) · [SpinButton](https://fluent2.microsoft.design/components/web/react/core/spin/usage)
- **Form editors** exercises an export form in Field Notes. The tests drive the info popover, field associations, numeric bounds, secure reveal, paste, IME and multiline scrolling. [Gallery captures](evidence/form-editors.png)

## Overlays

- Popover uses Kit's anchored layout and light dismissal, with keyboard access to supplemental controls. Flyout uses the same layout with a focus trap. Nested flyouts mount above their parent and Escape closes one surface at a time, restoring focus to its trigger. Tests cover the four window edges and tracking an anchor while its viewport scrolls. [Fluent Popover](https://fluent2.microsoft.design/components/web/react/core/popover/usage) · [Windows Flyout](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/dialogs-and-flyouts/flyouts)
- TeachingTip adds a heading, explanatory text, dismissal and an optional action. Kit can anchor it to an existing element so the target keeps its own action and accessibility role. Fluent Tooltip uses Hobel's shared hover and focus timing for plain-text help. [TeachingTip](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/dialogs-and-flyouts/teaching-tip) · [Tooltip](https://fluent2.microsoft.design/components/web/react/core/tooltip/usage)
- Kit's headless drawer provides inline layout or modal focus trapping and reserves the caption band, safe area and keyboard inset. The Fluent drawer supplies the header, body and footer. The gallery changes an actual export format and reference setting, with separate inline and modal layouts. [Fluent Drawer](https://fluent2.microsoft.design/components/web/react/core/drawer/usage)
- Run `cargo run -p hobel-fluent --example gallery -- --scene overlays` to open **Export preview**. [Overlay captures](evidence/overlays.png) · [Tooltip capture](evidence/overlay-tooltip.png)

## Checked trees and collections

- Kit stores subtree checkbox state separately from row selection and expansion. A fully checked branch passes its value to children loaded later. Ancestors summarize child state, including collapsed or filtered children. Space and checkbox presses change the check state. Row presses select, and the chevron or arrow keys control expansion. [Fluent Tree](https://fluent2.microsoft.design/components/web/react/core/tree/usage)
- Fluent ListRow supplies the visual content for a stable Kit ListItem or SortableItem. Field Notes demonstrates an outing queue whose two groups can exchange notes with the pointer or keyboard. The existing Kit sortable state machine supplies the insertion guide, edge auto-scroll, accessible announcements and cancellation. [Fluent List](https://fluent2.microsoft.design/components/web/react/core/list/usage)
- FileDropZone accepts desktop file batches by extension and requires the source to allow the chosen operation. Field Notes accepts Markdown and plain text under Copy and shows the accepted basenames. Tests reject mixed unsupported batches and verify that they leave the displayed list alone. [Windows drag and drop](https://learn.microsoft.com/en-us/windows/apps/develop/data/drag-and-drop)
- Open **Components → Trees and dates** for the Field guide or run `cargo run -p hobel-fluent --example gallery -- --scene collections` for the queue and drop zone. [Collection captures](evidence/collections.png)

## Calendar, time and color

- CalendarView uses the same Kit civil calendar as DateField. The inline view keeps a single selected date and has a compact month header. Tests exercise limits, a leap day, crossing into the next month and physical arrow navigation in RTL. [Windows CalendarView](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/calendar-view)
- TimePicker pairs Kit's editable time segments with a focus-taking flyout. A draft picks hours, stepped minutes and AM/PM as applicable. Apply updates the accepted field. Cancel, outside press and Escape discard the draft and restore focus to the clock button. [Windows TimePicker](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/time-picker)
- ColorPicker composes the Kit spectrum with named swatches, RGB or HSV fields, hexadecimal input and optional opacity. The preview shows the current transparency. Kit preserves hue through neutral colors, synchronizes the editors and restores the current code when an invalid hex edit is committed. [Windows ColorPicker](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/color-picker)
- Run `cargo run -p hobel-fluent --example gallery -- --scene pickers` to start at the exhibit. [Picker captures](evidence/pickers.png)

## Rating and selection

- Kit stores the committed value in bounded whole or half-star steps and keeps pointer preview separate. The Fluent control paints outline, partial and filled stars, with an explicit readout beside them. Read-only displays expose a single accessible label. Disabled ratings retain their score. [Fluent Rating](https://fluent2.microsoft.design/components/web/react/core/rating/usage) · [Windows RatingControl](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/rating)
- Field Notes uses whole stars for personal ratings and a half-star group average. Flutter's Fluent UI package documents the same use of whole-star entry and fractional averages. [Flutter RatingControl](https://pub.dev/documentation/fluent_ui/latest/fluent_ui/RatingControl-class.html)
- Tests drive hover, mouse and touch activation, keyboard stepping, clearing, RTL, and assistive value actions. The same contrast palette test activates a Fluent switch and a Kit radio group. [Switch](https://fluent2.microsoft.design/components/web/react/core/switch/usage) · [RadioGroup](https://fluent2.microsoft.design/components/web/react/core/radiogroup/usage)
- Run `cargo run -p hobel-fluent --example gallery -- --scene ratings` to open **Route feedback**. [Rating captures](evidence/rating.png)

## Notebook commands

- Kit's `CommandSet` supplies identity, labels, icons, shortcuts and current state to each surface. One owning window handler consumes a held shortcut without firing its command again. Field Notes binds commands to note selection, preview details, sorting and archived note visibility. [Fluent Menu](https://fluent2.microsoft.design/components/web/react/core/menu/usage) · [Fluent Toolbar](https://fluent2.microsoft.design/components/web/react/core/toolbar/usage)
- MenuBar uses Kit submenu placement and restores focus one level at a time with Escape. CommandBar moves trailing actions into its overflow at measured widths and reserves a place for secondary actions. The gallery combines a scope-specific Toolbar with named command groups on the Ribbon's Notebook and View tabs. [Windows menus](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/menus) · [Windows CommandBar](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/command-bar) · [Windows Ribbon commands](https://learn.microsoft.com/en-us/windows/win32/windowsribbon/windowsribbon-introduction) · [Flutter CommandBar](https://pub.dev/documentation/fluent_ui/latest/fluent_ui/CommandBar-class.html)
- Run `cargo run -p hobel-fluent --example gallery -- --scene commands`. Automated interaction tests switch top-level menus, enter and leave a submenu, suppress repeated shortcuts, change Ribbon tabs and resize with overflow open. The 1280-point dark capture shows keyboard entry into Note visibility. The 330-point light capture and accessibility tree show the checked action and disabled Open selection after one shortcut press and a repeat. [Command captures](evidence/commands.png)

## Workspace notifications

- InfoBar and MessageBar use the same inline surface for informational, success, warning and error messages. Distinct icons accompany every severity, including in contrast themes. Informational and success messages are polite live regions. Warnings and errors are assertive. At narrow widths, actions sit below the wrapping message. [Fluent Message bar](https://fluent2.microsoft.design/components/web/react/core/messagebar/usage) · [Windows InfoBar](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/infobar) · [Flutter InfoBar](https://pub.dev/documentation/fluent_ui/latest/fluent_ui/InfoBar-class.html)
- The Fluent Toaster renders Kit's window notification queue. An actionless toast lasts seven seconds by default. Actions stay available until invoked or dismissed unless given a timeout. Timed entries pause while either the pointer or keyboard focus stays in the region. The queue consumes an action before calling it and routes each announcement through the window's live region. [Fluent Toast](https://fluent2.microsoft.design/components/web/react/core/toast/usage)
- The dot, count and icon InfoBadge variants describe their named destination. Counts above 99 show `99+` by default. The Observation inbox exposes the actual count of 127 to assistive technology. [Fluent Badge](https://fluent2.microsoft.design/components/web/react/core/badge/usage) · [Windows InfoBadge](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/info-badge)
- Run `cargo run -p hobel-fluent --example gallery -- --scene notifications`. In a dark desktop frame the action sits beside its message. The compact light replay shows reflow and keyboard focus on Undo. The Desert contrast replay restores the river walk note, announces the result and returns focus to Refresh preview. [Notification captures](evidence/notifications.png)

## Settings disclosure and cards

- Preferences uses the reusable Fluent Expander for **Session details**. Accordion wraps each trigger in a heading, exposes its expanded state and associates it with the named region while open. Kit's expansion state uses stable section IDs. The collection exhibit opens one section at a time, while the display exhibit opens both independently. [Fluent Accordion](https://fluent2.microsoft.design/components/web/react/core/accordion/usage) · [WAI-ARIA accordion pattern](https://www.w3.org/WAI/ARIA/apg/patterns/accordion/) · [Windows Expander](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/expander) · [Flutter Expander](https://pub.dev/documentation/fluent_ui/latest/fluent_ui/Expander-class.html)
- Card accepts preview, header, body and footer slots. The river walk card is one button that opens the note. The collections card is a named group that contains separate Notebook and Archive buttons. An oriented Divider can announce a horizontal or vertical boundary, and a decorative rule stays out of the accessibility tree. [Fluent Card](https://fluent2.microsoft.design/components/web/react/core/card/usage) · [Fluent Divider](https://fluent2.microsoft.design/components/web/react/core/divider/usage)
- Run `cargo run -p hobel-fluent --example gallery -- --scene surfaces`. The light desktop replay opens one collection panel and two display panels with the keyboard. The compact Desert contrast replay shows stacked cards and both separator orientations. Tests cover Enter, Space, header and panel associations, tab order, single activation, and the pointer over the noninteractive card body. [Surface captures](evidence/surfaces.png)

## Contributor identity

- Kit's Avatar keeps a fallback visible until the shared image handle has pixels. Initials use the first grapheme of the first and last words, including combining marks. The Fluent avatar can use a team shape and an optional presence marker. [Fluent Avatar](https://fluent2.microsoft.design/components/web/react/core/avatar/usage) · [Windows Person Picture](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/person-picture)
- Persona exposes one name and a description with supporting text and the localized presence label. The presence-only layout keeps the glyph and status text. The focused overflow trigger in AvatarGroup names the exact number of hidden people and anchors a Kit menu; picking a person restores focus to that trigger. [Fluent Persona](https://fluent2.microsoft.design/components/web/react/core/persona/usage) · [Fluent AvatarGroup](https://fluent2.microsoft.design/components/web/react/core/avatargroup/usage)
- Run `cargo run -p hobel-fluent --example gallery -- --scene identity`. The desktop screenshot shows the overflow menu using the keyboard. The compact Desert contrast screenshot shows the selected contributor, distinct presence glyphs and focus returned to the trigger. Tests cover a pending photo, failed decoding, single-word and non-Latin names, grapheme-safe initials and spoken names in the accessibility tree. [Identity captures](evidence/identity.png)

## Notebook covers and media

- Image uses Hobel's cache and fit modes in a stable frame. An app can replace the placeholder and supply alternate text when it conveys information. Decorative icons are hidden, while icon-only commands have names. Text exposes named typography roles and optional heading levels. Link uses Hobel's glyph hit and focus geometry across wrapped lines. [Fluent Image](https://fluent2.microsoft.design/components/web/react/core/image/usage) · [Fluent Icon](https://fluent2.microsoft.design/components/web/react/core/icon/usage) · [Fluent Text](https://fluent2.microsoft.design/components/web/react/core/text/usage) · [Fluent Link](https://fluent2.microsoft.design/components/web/react/core/link/usage)
- Carousel mounts one slide at a time. Manual navigation announces the title and position. Optional rotation begins on request and pauses on navigation, hover, focus entry, a hidden window or reduced motion. Kit schedules only its next deadline. Hobel provides the same live reduced-motion setting to handlers and polls. [Fluent Carousel](https://fluent2.microsoft.design/components/web/react/core/carousel/usage) · [WAI-ARIA carousel pattern](https://www.w3.org/WAI/ARIA/apg/patterns/carousel/)
- Run `cargo run -p hobel-fluent --example gallery -- --scene media`. The desktop replay uses a physical Right arrow in RTL to wrap to the unavailable archival preview. The compact light replay focuses a two-line link to the river walk note. Runtime tests also exercise the link's activation geometry and pause rotation under changed system settings. [Media captures](evidence/media.png)

## Route summary loading

- Kit provides decorative text lines, circles and blocks with dimensions set by the caller. Fluent adds a synchronized pulse, a still treatment for reduced motion and a visible outline in contrast palettes. A named Spinner covers unknown progress. [Fluent Skeleton](https://fluent2.microsoft.design/components/web/react/core/skeleton/usage) · [Fluent Spinner](https://fluent2.microsoft.design/components/web/react/core/spinner/usage)
- Prepare summary finds active notebook notes, counts batches as progress becomes measurable and presents the result in the same space as the placeholders. Try unavailable notebook simulates a source failure. The status announces the start and the outcome, and the result region exposes its busy state. Either command can start a fresh attempt, leaving focus on the command. [Fluent Progress bar](https://fluent2.microsoft.design/components/web/react/core/progressbar/usage) · [Fluent Wait UX](https://fluent2.microsoft.design/wait-ux)
- Run `cargo run -p hobel-fluent --example gallery -- --scene loading`. Gallery tests cover focus, unchanged result bounds, reduced motion, cancellation, recovery and an idle frame after settling. The optimized loading motion replay covered success and failure at 120 frames per second with zero findings. [Loading captures](evidence/loading.png)

## Navigation and tabs

- Field Notes uses `NavigationView` for its expanded pane, icon rail and compact menu. Destination keys stay stable when the pane becomes a rail. The gallery tests verify that focus and the selected route survive the change and that Back restores the previous destination. [Fluent Nav](https://fluent2.microsoft.design/components/web/react/core/nav/usage) · [Windows NavigationView](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/navigationview)
- `TabBar` uses Kit's roving focus and exposes the selected tab's associated panel. The gallery switches between horizontal and vertical tabs as space changes. Tests cover arrows, Home, End, a single entry in the Tab order, disabled tabs and manual activation in RTL. [Fluent Tablist](https://fluent2.microsoft.design/components/web/react/core/tablist/usage)
- The note path shows Overview, its collection and the current note. In a narrow editor, `BreadcrumbOverflow` keeps Overview and the current note visible and puts the collection in a named menu. Escape returns focus to the overflow button. Tests also open Notebook from the menu with the keyboard. [Fluent Breadcrumb](https://fluent2.microsoft.design/components/web/react/core/breadcrumb/usage)

[Rendered desktop and compact states](evidence/navigation.png). The accessibility tree identifies **Component categories** as the tab list and associates **Basic controls** with its active panel. It also names **More locations** and exposes **Notebook** as the focused menu item when the overflow opens.

## Starting point before the redesign

| Area | Current entry points and behavior |
| --- | --- |
| Shell | `crates/hobel-fluent/examples/gallery/main.rs`, `view` and `navigation` build a 208-point rail and an icon strip below 720 points. The shell owns an app focus flag for the opt-in Mica path. `crates/hobel-fluent/src/title_bar.rs` lays out leading, center, and trailing slots inside caption reservations, with flexible gutters. |
| Pages and controls | `crates/hobel-fluent/examples/gallery/workspace.rs` builds all pages. Overview uses a large gradient hero and narrow utility cards. Preferences has two switches inside one panel. The editor uses a generic heading and a separate Back button. The app has real note data and stable note IDs in `state.rs`. `crates/hobel-fluent/src/{theme,navigation,panel,button,switch}.rs` cover basic appearances. |
| Search | `workspace.rs::page` replaces the route's body whenever the query is nonempty. `crates/hobel-fluent/src/search_box.rs` provides text editing, Escape and clear. `crates/hobel-kit/src/overlays/{combobox,popover}.rs` and `crates/hobel-kit/src/headless/popover.rs` are the first places to look for positioning, keyboard or focus behavior to share. |
| Host | Hobel's `crates/hobel/src/runtime/cx/window.rs`, `runtime/input/titlebar.rs`, `window/titlebar.rs`, `window/titlebar/caption.rs` and `platform/win32/frame.rs` own geometry, caption controls and non-client input. Focus enters through `runtime/frame/wakes.rs`. `Cx::window_backdrop()` reports host acceptance. An accepted backdrop may still be visually unavailable while inactive. |

## Slice 1 — Produce the target frames

**Input:** the measured gaps in the audit, current gallery content, and the four baseline PNGs. **Output:** a short visual decision record and rendered design frames under this plan's `evidence/`. Use the existing Field Notes routes and synthetic seed data.

- [x] At 1502×950 and 1×, sketch two neutral directions. Compare a persistent pane with stacked page sections against a persistent pane with a dashboard composition on the overview only. Choose the dashboard for Overview and the stacked treatment for Notebook, note detail, and Preferences if both preserve a shared body edge and route continuity. Record the decisions on structure, density, and content in the evidence.
- [x] Render five target frames at that size in dark: Overview at rest, Notebook with a row hovered, Edit note reached from Notebook, Preferences with one section expanded, and search open while Preferences remains visible. Also render light Preferences and a 330-point compact view. Use the reference screenshots beside each applicable frame at the same scale. The frames must identify which features are static, interactive, or disabled.
- [x] Write a small role-based token sheet and written annotations for the frames. Cover foundation, raised row/panel, hover, pressed, selection, divider, primary/secondary/disabled foreground, focus, and overlay surfaces, plus title, section, row and supporting type. Start with neutral foundation and layered panels. Use the app accent for interactions and selected state. Use the sampled Windows colors to establish relative separation. Define actual Field Notes values for dark, light and forced colors. Record the 4, 8, 12, 16, 24, and 32-point spacing choices where used.

**Target geometry to validate in the frames:** title band 44–48 points, input 32–34 points. At 1502 points the field is 440–480 points wide and its midpoint is within 24 points of the window midpoint when both caption reservations and the title fit. Expanded rail is 256–280 points and body is capped at 1000–1080 points with shared edges for headings and sections. List/setting rows start with 56–68 points in ordinary mode and grow for wrapping text, with 6–8 points between separate cards. Overview has a compact identity/command line and two content columns around a 55:45 split. Its two columns contain useful note collections and settings entry points. Avoid decorative hero banners and an icon-only strip as the sole narrow navigation. At 330 points use a single scrolling content column and a labeled navigation trigger.

**Done when:** the evidence has side-by-side visual findings for silhouette, hierarchy, density, state and layering. The Overview and Preferences frames have a coherent shared shell, and the search frame preserves its underlying page. The design record explains intentional departures and leaves an implementer enough dimensions and states to build all frames. This gate requires a visual review.

## Slice 2 — Build the shared shell and tokens

**Depends on Slice 1.** Implement the selected visual frames first on Overview and Preferences with the existing route bodies.

- [x] Extend `src/theme.rs` and the relevant Hobel Fluent skin files with the role tokens from Slice 1. Resolve forced colors from the actual platform palette. Use paired foreground/fill roles for active controls and preserve the app's existing sans slot. Keep palette values and layout metrics owned by the theme and shell, respectively.
- [x] Move the duplicated composition and breakpoint logic out of gallery `main.rs` into a reusable shell in `hobel-fluent`. Keep route transitions and selection in gallery `state.rs`. The shell consumes an app title, navigation and page content; it owns width decisions, the pane/viewport geometry and scroll boundary. Start with expanded at 1000+, compact rail at 720–999, and an accessible menu at 330–719 points. Let larger text collapse sooner if the required content no longer fits.
- [x] Update `src/title_bar.rs` so a symmetric center position is attempted using the window midpoint, then clamped to the free area between title/commands and actual host caption reservations. Move the search field below the chrome at compact widths. Retain one live textbox across the layout change, or restore its focus and selection explicitly through Hobel's existing focus and edit model when the old view unmounts. Keep the non-client hit test in Hobel. Never infer the caption reservation from a fixed Windows button width.
- [x] Extend `tests/components.rs` for both sides' reservations, LTR/RTL, a long translated title, and the width boundaries (719/720 and 999/1000). Exercise keyboard tab order and drag hits over spaces between interactive slots. Verify that switching shell mode preserves the query, selected route and any focused text caret.

**Done when:** desktop Overview and Preferences share body geometry, have one current navigation item, and visually match the selected shell frames. At 330 the window actions, menu, search and content remain operable without clipping or horizontal scrolling. At 1502 wide the shell passes the measurements in Slice 1 based on the rendered tree, and produces dark/light captures at the specified scale.

## Slice 3 — Compose the actual pages and settings controls

- [x] Add a reusable settings row with label/supporting text/icon/action slots and a disclosure variant using `hobel-kit/src/headless/disclosure.rs`. A row is either a full-row action or a container for separate controls. Use one keyboard stop for the former and native semantics for switch/disclosure state. Add wrapping and share the row layout across Notebook, Preferences and the component gallery.
- [x] Replace the Overview gradient hero with a compact workspace header and useful grouped actions. Build the two-column desktop composition from existing notes, collections and preferences. Preserve a single column below the tested content-width breakpoint. Use original Field Notes treatments for icons and grouping. Dense list and detail pages show real notes, not decorative copies of system settings entries.
- [x] Give Notebook and Edit note a shared page-header hierarchy. Edit note shows its section in a breadcrumb, retains the Notebook or Archive selection, and makes Back return to the originating collection and position. Preferences groups existing settings with a real disclosure path and uses descriptive off/on and disabled states only where the setting behavior warrants them.
- [x] Add captures of hover, focus, selection and expanded states plus a compact long-title case. Re-run the existing note CRUD and preferences flows and verify one accessible invocation per control and no clipped descriptions.

**Done when:** the page frames satisfy the agreed density, grouping, type and state annotations and every visible action changes or navigates real demo state. The gallery tests selection, disclosure, switch, and route behavior rather than relying on static render assertions alone.

## Slice 4 — Layer search over the current route

- [x] Use existing combobox/popover mechanics where they fit. Implement the suggestion state in a typed state machine. The default route remains mounted and retains its scroll position while typing. An anchored list owns loading/empty/match states and dismissal, while the editor retains focus and IME ownership. Style the focused input's lower edge and match the popup's width and leading edge to the input when space allows. Retain a strong keyboard focus treatment in forced colors. Enter on a selected result or clicking one navigates. An explicit all-results action may use the existing results route.
- [x] Add deterministic gallery scenes for focused search, an active suggestion over Preferences, and no match. Exercise Arrow Up/Down, Enter, Escape, clear, click-away, keyboard focus return and IME composition. Constrain the panel to available space at narrow widths and keep it out of the caption overlay. The tree exposes the active result, and there is no Tab trap.

**Done when:** the search frame shows the original page behind the suggestion panel, its first result is reachable by keyboard, and closing it leaves route, focus and scroll in the specified state.

## Slice 5 — Prove the Windows integration and promote the showcase

- [x] Verify native caption hit testing and system-command routing. The live window reports maximize, free drag and client regions at 96 and 120 DPI. Non-client double-click messages maximize, and the system restore command returns to the previous size.
- [x] Move the open search popup between real displays at 100% and 125% DPI. The same window resizes and returns to 100% without losing the query, suggestion or Preferences route. Run the compact keyboard sequence at both scales and inspect focus and menu placement. [Native Windows evidence](evidence/running/results.md#native-window-follow-up)
- [x] Track the first Notebook transition in a native `--profile perf` run. The first transition frame costs more than the repeat, with most of the difference in encoding and submit. Each of three runs records zero draws over its three-second idle interval. [Native frame measurements](evidence/running/results.md#window-frame-measurements)
- [x] Promote the verified Windows Overview to the crate README and link the ten-state comparison.
- [x] Verify Mica and caption activation against the foreground compositor. The same window switches to a solid canvas when inactive, when Windows transparency is off and when the Desert contrast theme is enabled. The existing focus handler tracks activation across the two windows. [Foreground appearance captures](evidence/running/windows-mica.png)
- [x] Repeat with a live window at 150% DPI and move it to 100%. Verify drag, double-click, maximize, restore and Snap Layouts via hover and Win+Z at both DPIs. Win+Z also placed the test window in the chosen snap zone. PowerToys owns the global Alt+Space shortcut on the test host. Delivery of the Alt+Space messages to Field Notes opened its native system menu. [Foreground Windows results](evidence/running/results.md#foreground-windows-verification)
- [x] Verify Narrator speech for Menu, the title-bar search field and the selected search suggestion. Restore the test display, contrast, transparency and Narrator settings. [Narrator Speech Recap](evidence/running/windows-narrator.png)

The Windows verification covers the foreground shell, caption behavior, search, and the app's idle and first-transition measurements. Coverage for other desktop operating systems depends on live checks of caption avoidance and the opaque fallback on those hosts.

## Run and record the gates

```powershell
cargo fmt -p hobel-fluent -- --check
cargo clippy -p hobel-fluent --all-targets --no-deps
$env:HOBEL_PAINT_KEEP_STRICT = '1'
cargo test -p hobel-fluent
cargo test -p hobel --lib titlebar
$evidence = '.project/plans/0004-fluent-ui/evidence'
cargo run -p hobel-fluent --example gallery -- --scene overview --size 1502x950 --scale 1 --theme dark --snap "$evidence/after-overview-dark.png"
python -X utf8 scripts/check_artifacts.py .
```

Repeat the capture for Notebook, Editor, Preferences and anchored search in dark plus Preferences in light and Desert contrast. Repeat narrow captures at 330×640, mid-width at 800×760 and desktop at 1280×800. Compare corresponding states at the same scale before reviewing the unclipped full application. Put app-only captures, script fixtures and results in this plan's `evidence/`. Keep third-party screenshots linked to their public source and all private inputs outside the public repository.
