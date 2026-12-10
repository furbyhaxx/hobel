# Fluent visual audit

Reviewed December 9, 2026. The Windows 11 Settings references are the six images supplied in this chat, in attachment order. The fresh Field Notes baseline is commit `67a57506a` rendered headlessly at 1502×950, scale 1, in dark mode. The supplied images are 1502×949 pixels and their OS scale was unspecified. Coordinates below describe visible image bounds, with a small margin for edges and text antialiasing. They are evidence for proportions and hierarchy.

## The six supplied references

| Image | Observation | Concrete gap in Field Notes | Planning decision |
| --- | --- | --- | --- |
| 1 · Home at rest | The header runs across the window. Search spans about x493–1009, y9–41. The selected nav surface is about 280 px wide. Content begins around x400. A compact summary leads into two columns of task cards near y206. Flat neutral surfaces organize the page. | In the [Overview baseline](baseline-overview.png), the search field is x495–895, the selected surface is about 180 px wide, and content starts around x325. A full-width colored hero occupies y126–280. The recent list dominates most of the body width. | Design the shared chrome/navigation and overview grid before styling buttons. Replace the hero with a short workspace summary and two useful content columns. |
| 2 · Home with a hovered row | The hovered row changes within its existing card, from approximately `#2B2B2B` to `#323232` at x700, y330. It retains the same icon, action and geometry. | The recent list shares one surface. It lacks strong row grouping and a comparable full-row state against neighboring rows in the supplied capture. | Specify quiet full-row hover, divider rhythm and a distinct keyboard focus state. Capture default and hover as a pair. |
| 3 · List and preferences | The page uses breadcrumbs and a leading command, then repeatable rows approximately 66–68 px high with about 5–8 px between them. Preferences align status text and a trailing switch or action to the same right edge. | In the [Preferences baseline](baseline-preferences.png), the single outlined panel contains two unadorned text rows and leaves most of the page empty. The editor and preference controls have different page-header structures. | Introduce a settings-row primitive, shared page header, labeled control states and separate sections for distinct jobs. Use existing note data for the analogous list. |
| 4 · Detail page | The selected section remains visible. Breadcrumbs identify the parent route and current item. An identity row carries object status and the contextual action. Separate action rows follow; disclosure and external actions are visually distinct. | In the [Editor baseline](baseline-editor.png), there is a generic page title, a detached Back button and a form in a bordered block. The note belongs to the active pane but its context is absent from the heading. | Give note detail a breadcrumb, coherent heading/action region and clear action roles. Return to the collection that opened it and restore its scroll position. |
| 5 · Status and expanded support | A compact status summary precedes named sections. Disabled rows have explanatory text and quieter visuals. A disclosure reveals secondary actions below its header. | The gallery demonstrates switches and button variants but its Preferences flow lacks a disclosure and real contextual control states. | Add a useful advanced preference and a disclosure that actually expands. Capture disabled visuals only in a real unavailable state. |
| 6 · Search open over a page | Typing leaves the current route and nav selection visible. A compact list sits immediately below the focused input, with a current result and a separate supporting area. | In the [Search baseline](baseline-search.png), typing swaps the underlying route for a results-only page and removes the original navigation selection. | Separate typing, suggestion selection and route navigation. Build and prove an anchored popup before the search slice is accepted. |

### Surface samples

- The Home canvas at (350, 220) is `#202020`, a raised card at (750, 230) is `#2B2B2B`, and the identical row position in images 1 and 2 moves from `#2B2B2B` to `#323232`. Neutral surface relationships account for most of the hierarchy.
- In the search reference the unselected result surface is `#2C2C2C` at (780, 135) and the highlighted result is `#383838` at (750, 80). Use separate overlay, active-result, and focus roles. The supplied capture connects the focused field and popup with an accent lower edge.
- Use the sampled pixels to judge surface layering. Establish DWM material behavior in the live Windows gate.

## Public references inspected

| Reference | Decision it supports |
| --- | --- |
| [Microsoft WinUI application shell screenshot](https://learn.microsoft.com/en-us/windows/apps/develop/ui/images/winui3-app-structure-example.png) and [layout guide](https://learn.microsoft.com/en-us/windows/apps/develop/ui/windows-app-sdk-app-structure) | A shared base layer behind the title and navigation, with content surfaces above it. |
| [Microsoft custom title bar screenshot](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/images/titlebar/title-bar-custom.png), [title bar guide](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/title-bar), and [Snap Layouts guide](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-snap-layout-menu) | Treat the header as window chrome. Keep app commands separate from the host's non-client behavior. |
| [Microsoft navigation selection screenshot](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/images/navigation-view-selection.png) and [NavigationView guide](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/navigationview) | The left pane uses a single leading indicator. Give menu and route changes separate state so the app can preserve orientation across widths. |
| [Microsoft settings page screenshot](https://learn.microsoft.com/en-us/windows/apps/design/app-settings/images/appsettings-layout-navpane-desktop.png), [settings page guide](https://learn.microsoft.com/en-us/windows/apps/design/app-settings/guidelines-for-app-settings), and [SettingsCard](https://learn.microsoft.com/en-us/dotnet/communitytoolkit/windows/settingscontrols/settingscard) | Real control rows take a label, optional explanation, and a trailing action. Separate static, full-row, and embedded-control behavior. |
| [Microsoft search entry](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/images/controls-autosuggest-entrypoint.png), [expanded search](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/images/controls-autosuggest-expanded-01.png), and [AutoSuggestBox guide](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/auto-suggest-box) | Search suggestions appear beside their input as an overlay. Keep focus and keyboard selection in one interaction model. |
| [Flutter Fluent UI live gallery](https://bdlukaa.github.io/fluent_ui/), [package](https://pub.dev/packages/fluent_ui), [source](https://github.com/bdlukaa/fluent_ui), and [NavigationView](https://pub.dev/documentation/fluent_ui/latest/fluent_ui/NavigationView-class.html) | Observed Home with a persistent app bar and left pane, then Settings in both expanded and compact pane mode. Compact mode narrowed the rail and kept the page selected. Use this as an example of a reusable shell with app-owned navigation, with Windows Settings as the primary styling and density reference. |
| [Fluent 2 foundations](https://fluent2.microsoft.design/design-tokens/), [typography](https://fluent2.microsoft.design/typography/), and [Windows material guidance](https://learn.microsoft.com/en-us/windows/apps/design/style/mica) | Define semantic roles and a type ramp, then check material and accessibility on the actual host. The Fluent 2 web theme remains a reference for shared language while Windows guidance drives desktop geometry. |

## Reproducing the Hobel baseline

These captures document the gallery before the approved redesign. To reproduce the baseline, use revision `67a57506a` and run the gallery with the corresponding scene and `--size 1502x950 --scale 1 --theme dark`:

```powershell
$evidence = '.project/plans/0004-fluent-ui/evidence'
foreach ($scene in 'overview', 'preferences', 'editor') {
    cargo run -p hobel-fluent --example gallery -- --scene $scene --size 1502x950 --scale 1 --theme dark --snap "$evidence/baseline-$scene.png"
}
cargo run -p hobel-fluent --example gallery -- --scene overview --size 1502x950 --scale 1 --theme dark --script "$evidence/search-repro.json" --frames 50 --snap "$evidence/baseline-search.png"
```

The baseline is a layout and interaction comparison. These headless renders leave native activation, window frame and material validation for the live Windows gate.
