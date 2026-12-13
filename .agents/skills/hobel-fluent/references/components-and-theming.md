# Hobel Fluent Components & Theming Reference

Read this reference when picking `hobel-fluent` components, wiring `FluentScope`, binding forms, or styling overlays and notifications.

## Component selection map

- **Shell & navigation:** `TitleBar` (drag regions + caption reservations, leading/center/trailing slots), `NavigationView` / `PaneMode` / `NavigationItem`, `BreadcrumbBar` / `BreadcrumbItem` / `BreadcrumbOverflow`, `TabBar` / `TabItem` / `TabActivation`, `Drawer` / `DrawerEdge` / `DrawerViewport`, `Panel`.
- **Commands & menus:** `MenuBar` / `MenuBarState` / `MenuGroup` / `CommandMenuItem`, `CommandBar` / `Toolbar`, `Ribbon` / `RibbonTab` / `RibbonGroup`, `MenuButton`, `SplitButton`, `CompoundButton` (backed by Kit `CommandSet` — call `CommandSet::handle_shortcut` once from the window key handler).
- **Inputs & forms:** `Button` / `ButtonAppearance`, `Switch`, `Field` / `FieldValidation` / `FieldBinding` / `Label` / `InfoLabel`, `TextBox`, `TextArea`, `PasswordBox`, `NumberBox`, `SpinButton`, `SearchBox`, `SuggestingSearchBox` / `SearchSuggestions`, `EditableChoice` / `EditableChoiceState` (editable combobox / autosuggest / tag picker), `controls::{Checkbox, RadioGroup, RadioItem, Slider, Select, Combobox}`, `RatingControl`.
- **Pickers:** `CalendarView` / `controls::DateField` / `DatePicker`, `TimePicker` / `TimePickerState` (keeps draft separate from accepted `TimeFieldState`), `ColorPicker` / `ColorPickerState` (RGB/HSV/hex/opacity).
- **Data & collections:** `Table`, `DataGrid` (over Kit virtualized table with stable row IDs), `TreeView` (`cascade_checks()` for checked/mixed/unchecked branches), `ListRow` / `controls::{List, ListItem}`, `controls::{SortableList, SortableGroup, SortableItem}`, `FileDropZone`, `SettingsRow`, `Card`, `Accordion` / `AccordionItem` / `AccordionState` / `Expander`, `Divider`, `Tag` / `TagGroup`, `Carousel` / `CarouselSlide` / `CarouselState` (connect `CarouselState::poll` to the window clock).
- **Identity, media & status:** `Avatar` / `Persona` / `AvatarGroup` / `Presence` / `PresenceKind`, `Image`, `Icon`, `Text` / `TextRole`, `Link` / `LinkAppearance`, `InfoBar`, `MessageBar`, `NoticeIntent`, `Toaster` / `ToastQueue` / `ToastNotice` (poll `ToastQueue` from the deadline-owning window), `InfoBadge`, `controls::Badge`, `controls::Progress`, `ProgressRing`, `Skeleton`, `Spinner`.
- **Overlays:** `Tooltip` (plain-text help on hover & keyboard focus), `Popover`, `Flyout` (takes focus, supports nested flyouts), `TeachingTip` (anchored guidance with dismiss + optional action).

## Theme, scope, and backdrop rules

- **Window theme:** `FluentTheme::for_window(cx)` resolves system dark/light, Windows accent, and forced-color high contrast. `with_accent` customizes brand color only when system forced-colors are inactive.
- **Scoped overrides (`FluentScope`):** pass the resolved scope explicitly to the trigger, its popup/flyout, and any nested Kit control so overlays stay consistent when accent or contrast changes while open.
- **Mica / Acrylic:** use solid `theme.canvas()` fallback whenever the window is inactive, backdrop is unsupported, or reduced transparency / forced colors are active.
- **Accessibility:** keep Tab, arrow-key roving focus, Home/End, Escape dismissal, focus restoration, and forced-colors contrast intact; check against `crates/hobel-fluent/examples/gallery/` scenes.
