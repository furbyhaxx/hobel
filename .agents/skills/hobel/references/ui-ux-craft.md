# Hobel UI/UX Craft, Design Systems, Motion, and Accessibility

Read this reference when choosing a design system, theming with `Kit`, picking `hobel-kit` components, building smooth spring/layout/hero animations, or checking accessibility, i18n, and RTL.

## Choosing a design system

| App type | Use | Notes |
| --- | --- | --- |
| Any app of its own (desktop, phone, tablet, web) | `hobel-kit` with `Brand::new(hue)` and `BRAND.kit(cx.system_dark(), cx)` | One hue gives colours, type, corners and control sizes for light, dark, touch and high contrast. This is what `hobel create` sets up. |
| A palette that is already fixed | `Kit::from_palette(PaletteSeed { bg, fg, accent })` | Derives the other colours from three. Control sizes stay the kit's defaults. |
| Gallery or tool with no look of its own | `Kit::for_cx(cx.system_dark(), cx)` | Neutral grey with touch sizing. Reserve `Kit::neutral(dark)` for tests and code without a `Cx`. |
| Windows / Fluent 2 desktop workspace | `hobel-fluent` (load skill `hobel-fluent`) | Fluent 2 visual tokens, `TitleBar`, `NavigationView`, `CommandBar`/`Ribbon`, `DataGrid`, Windows Mica/Acrylic. |
| OpenCode aesthetic reference | `themes/opencode` (`hobel-theme-opencode`) | Reference external theme crate proving how brand tokens, fonts, and SVG icons plug into `Kit`. |

## Visual hierarchy and token discipline

- Read colours, type, corners and shadows from `Kit` (`k.c.*`, `k.ty.*`, `k.radius.*`, `k.elevation.*`) and never write a hex value in a screen.
- Give a category its own colour with `oklch(if k.dark { 0.78 } else { 0.55 }, 0.14, hue)`, in `theme.rs`. Only the hue changes between categories, so all stay readable.
- Respect `cx.system_dark()`, `cx.system_text_scale()`, `cx.system_increased_contrast()`, `cx.system_reduced_transparency()`, and `cx.is_reduced_motion()`.
- Prefer Hobel's continuous corners (`.continuous_corners()`), crisp hairlines (`hairline(k.c.border_weak)`), soft clip fades (`.scroll_edge_fade(...)`, `.clip_soft(...)`), and layered elevation shadows over harsh 1 px boxes and abrupt clip cuts.

## `hobel-kit` component selection guide

### Controls and forms
- **Actions:** `Button`, `IconButton`, `FloatingActionButton`, `ProgressButton`. `Button` and `IconButton` take `.control_size(ControlSize::Regular)` or another of five sizes. Name each icon button with `.label(..)` or `.help(..)`. Help doubles as a tooltip. With both, the label is the name and help is the description.
- **Selection:** `Switch` (compact/standard/`.flat()`), `Checkbox` (supports tri-state mixed), `RadioGroup`/`RadioItem`, `SegmentedControl` (`.as_tabs()`), `Slider`, `Chip` (`ChipVariant::Filter`, etc.).
- **Text & structured input:** `TextInput` and `TextArea` (wrapping `hobel::TextEdit` with marks, `Mark::Pill` chips, `.password_reveal()`, `.plain()`), wrapped in `Field` + `FieldBinding` for labels, helper text, and validation (prefer `Field` + `TextInput` over legacy `TextField`). Also `NumberField` (stepper + scrub), `DateField`/`DatePicker`/`MonthGrid`, `TimeField`/`TimePickerState`/`DateTimeField`, `ColorPicker`/`ColorFields`, `SearchBar`, `ShortcutRecorder`.

### Overlays and feedback (mount via `hobel_kit::root(body, layer)`)
- **Modals & sheets:** `Dialog` (with `.footer(..)` and `.bottom_aligned()`), `BottomSheet` (`BottomSheet::mount` with drag detents — see `hobel-mobile`), `headless::Drawer`.
- **Anchored popups:** `Popover`, `HoverCard`, `Menu` / `context_menu` (nested submenus, WAI-ARIA keyboard nav), `Select`, `Combobox` / `PopupList` (virtualized fuzzy listbox), `Tooltip`.
- **Status & loading:** `Toast` / `ToastRegion` / `ToastStack` / `ToastQueue`, `Spinner`, `Loader`, `Progress`, `ProgressCircle`, `Skeleton` (set busy/status on the containing region).

### Rich content & data display (first-party in `hobel-kit`)
- **AI / knowledge / developer apps:** streaming `Markdown` (feature `markdown`: GFM tables, task lists, code frames, KaTeX `math` feature, 17 native `mermaid` diagrams via `hobel-mermaid`, 80-language `syntax` via `hobel-highlights`), `CodeEditor`, virtualized `DiffView` (unified/split), `Tree` / `FileTree` (virtualized 50k+ nodes, `.cascade_checks()`), `Table` / `TableState` (virtualized, sortable, resizable/reorderable columns), `BarChart`, `LineChart`, `FilePicker`, `ImageZoom` / `Stage`, `ZoomPan` / `Canvas`, `SortableList`, `RollingText` / `Cascade`, `Card`, `Accordion`, `Collapsible`, `Badge`, `Avatar`, `ListTile`, `EmptyState`, `ScrollBarStyle`.

## Motion and choreography

- **Springs first:** use `Spring::new(duration, bounce)` or tokens (`tok::motion::SNAPPY`, `SMOOTH`, `BOUNCY`, `DEFAULT`, `SETTLE`, `REFLOW`, `POP`) on `.motion(..)` / `.frame_motion(..)` / `.transition_motion(..)` / `.press_motion(..)`. Retargeting preserves exact `(x, v)` automatically.
- **Presence & exit transitions:** attach `.transition(Transition::opacity() | scale | move_edge | slide | blur_replace | reveal)` on keyed conditional children; Hobel keeps exiting nodes mounted until they settle.
- **Shared-element hero flights:** pair `.matched("shared-id")` on source and destination keyed elements so geometry interpolates smoothly across view changes.
- **Streaming content:** use `El::streaming` / `GrowthSpec` (`GrowTrack`) for smooth C2 jerk-limited height growth on streaming AI/chat transcripts.
- **Reduced motion:** `Scene` automatically collapses spatial travel to `REDUCED_FADE` when `cx.is_reduced_motion()` is true; custom gesture/loop code must also check `cx.is_reduced_motion()`.

## Accessibility, i18n, and RTL

- **Grid selection:** on custom `row` and `gridcell` elements, use `.checked(selected)` for AccessKit selection and `aria-selected`. Kit tables with cell navigation mirror row selection on each cell. Localize the Escape announcement through `hobel::labels::set_labels` with `Label::SelectionCleared`.

- **Semantic annotations:** set `.role(..)` and `.label(..)` on custom interactive controls, `.checked(..)` / `.expanded(..)` / `.selected(..)` for state, `.focusable(true)` + `.focus_ring(..)` for keyboard focus, and `.modal_tx(..)` / `.focus_return(..)` for modals.
- **Live announcements:** call `tx.announce("Saved", LiveRegion::Polite)` (or `Assertive` for urgent errors) without stealing focus.
- **Touch targets:** build controls with the kit from `Brand::kit` or `Kit::for_cx` so touch devices automatically get >=44 pt targets, and assert `TestApp::a11y_issues` in tests. A control that must stay drawn small (a 20 pt copy icon, a 28 pt disclosure row) keeps its size and takes the target through an invisible hit area: `.hit_outset(12.0)` or `.hit_outset_sides(left, top, right, bottom)` on the element that takes the input. Layout and pixels do not change; the area stops at a clipping or scrolling ancestor's edge, never takes another element's own box, and shows in the accessibility bounds, so the 44 pt check passes. Keep the areas of neighbouring controls apart: `a11y_issues` reports overlapping ones as `A11yIssueKind::HitAreasOverlap`.
- **i18n (`hobel-i18n`) & RTL:** compile JSON message catalogs to checked Rust keys (`Key::named`, `PluralKey::named`), format CLDR plurals/numbers/lists with `LocaleFormats`, discover locales via `hobel_i18n::system_languages()`, and set `El::dir(Direction::Ltr | Rtl | Auto)` with logical inline padding (`ChromeInsets::inline_padding`).
