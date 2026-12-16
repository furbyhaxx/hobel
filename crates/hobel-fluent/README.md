# Hobel Fluent

Run the Field Notes showcase to try a Fluent desktop workspace.

```sh
cargo run -p hobel-fluent --example gallery
```

![Field Notes on Windows with recent notes, collections and reading preferences](demo/windows-overview.png)

Create and edit a note, find it with **Search notes**, and use **Archive note** and **Restore note** to move it between collections. **Preferences** changes list density and the editor’s word count. **Components** includes a browsable icon catalog, selection and range inputs, a tree, a calendar, a context menu, a confirmation dialog, a tooltip and a separate editable scratchpad window. Open **Menus and windows** and right-click **Notebook** to use its commands. Demo data lives in memory for the session.

Under **Components → Pickers**, type `rdg` in **Habitat**, then use the arrow keys to choose one of the two Ridge trails. In **Field guide query**, press Enter to submit a suggestion or your own query. In **Observation tags**, add tags and remove them with their buttons or press Backspace in the empty field. Open this exhibit directly with `cargo run -p hobel-fluent --example gallery -- --scene choices`.

Open **Archive** for a read-only note count and a sortable grid. Select a note and press Enter to open it. The [gallery archive source](examples/gallery/archive.rs) shows how to give both views columns, stable row IDs, and cell content.

Run `cargo run -p hobel-fluent --example gallery -- --scene overlays`. Under **Export appearance**, open **Preview export accent** and choose **Change accent**. The trigger and popup change together. The surrounding card keeps the window theme.

The [scope example](examples/gallery/catalog/overlays.rs) resolves the window theme on each view build. A `FluentScope` is a value that the caller passes explicitly. Copy the parent and apply overrides to that copy. Pass the child’s `theme()` to the trigger and popup content, and the same child to `Popover::build_scoped` for the popup surface and Kit styling. Use the whole scope as the memo version. To remove an override, derive the child again from the current parent without that override. Keep siblings and native captions on the window theme. System contrast takes precedence over local colors.

Run `cargo run -p hobel-fluent --example gallery -- --scene pickers` to start at the outing calendar, time pickers and marker color. Use the calendar’s arrow keys to cross from February 29 into March. Open **Departure time** for 15-minute steps in a 12-hour clock, or **Check-in time** for 5-minute steps in a 24-hour clock. Apply confirms the draft. Cancel, Escape and clicking outside discard it. In **Marker color**, choose RGB or HSV, edit a channel or hex code, and adjust the preview’s opacity.

Run `cargo run -p hobel-fluent --example gallery -- --scene ratings` to open **Route feedback**. Hover over a star to preview the score, then click or tap to save it. Use the arrow keys to adjust the focused rating and press Delete or select the same star again to clear it. The exhibit also shows a read-only average and a disabled rating. Enable **Right-to-left ratings** to try the mirrored input order.

Run `cargo run -p hobel-fluent --example gallery -- --scene commands` to open **Notebook commands**. Open **View → Note visibility** with the arrow keys and press Escape to go back one menu. Toggle **Include archived** with the platform shortcut shown in the menu. Narrow the window and open **More commands** to find the same action there.

Run `cargo run -p hobel-fluent --example gallery -- --scene notifications` to open **Export preview**. Select a note and refresh the preview for a timed notification. Archive the river walk note and use **Undo** to return it to the notebook. **Workspace activity** shows dot, icon and count badges.

Run `cargo run -p hobel-fluent --example gallery -- --scene surfaces` to open **Field notebook**. The river walk card opens its note. The collections card has separate Notebook and Archive buttons. In **Collection details**, open one section at a time. In **Display details**, keep both panels open while changing your notebook and editor settings.

Run `cargo run -p hobel-fluent --example gallery -- --scene identity` to open **Notebook contributors**. Use the `+2` button to select a hidden contributor and view their role and presence. The survey team uses a picture, and its reviewers use presence markers next to their names.

Run `cargo run -p hobel-fluent --example gallery -- --scene media` to open **Notebook covers**. Use the arrow buttons or keyboard arrows to browse the artwork, then follow a slide’s link to its note. Turn on **Right-to-left navigation** to reverse the controls. **Play slideshow** starts rotation, which pauses when focus or the pointer enters the carousel.

Run `cargo run -p hobel-fluent --example gallery -- --scene loading` to open **Route summary**. **Prepare summary** uses a spinner while finding notes and shows measured progress as it reads them. **Try unavailable notebook** shows the recovery state. The result panel keeps the same size throughout.

Under **Components → Form editors**, try the field info button, password reveal, keyboard steppers, and wrapping export notes. Clear **Workspace name** and select **Check name** to see inline validation. Open the exhibit directly with `cargo run -p hobel-fluent --example gallery -- --scene fields`.

Under **Components → Trees and dates**, use the Field guide checkboxes to select an export subtree. Use Space on the focused row to check it or the arrow keys to expand and collapse it. The **Outing queue** supports dragging and keyboard reordering between groups. Press Space to lift a note, use the arrow keys to move it, then press Enter to drop or Escape to cancel. **Source files** lists the names of accepted Markdown and text files from a desktop drop. Run `cargo run -p hobel-fluent --example gallery -- --scene collections` to start at the queue.

Open **Components → Menus and windows** and scroll to **Export preview** to try anchored help, nested flyouts, a teaching tip, and inline and modal export settings. Open this exhibit directly with `cargo run -p hobel-fluent --example gallery -- --scene overlays`.

At desktop widths the app places search in the custom title bar and uses a side navigation pane. Below 1000 points the pane becomes a rail. Below 720 points a labeled Menu opens the destinations and the same search field moves below the title bar. Typing searches active and archived notes over the current page. Up and Down select a suggestion, Enter opens it, and Escape dismisses it. Tab moves between controls. Enter or Space activates buttons and switches. On Windows, the window uses Hobel’s system-integrated caption controls.

In **Components**, Tab enters the selected tab, the arrow keys move between categories, and Home and End reach the first and last tabs. The tabs stack vertically when space is limited. In a narrow note editor, **More locations** opens the hidden Notebook or Archive ancestor. Escape returns focus to the overflow button.

Try the native Mica backdrop with `cargo run -p hobel-fluent --example gallery -- --mica`. The window uses a solid canvas when the backdrop is unavailable, the window is inactive, or contrast and transparency preferences call for solid surfaces.

## Use it in an app

Add `hobel-fluent` from the same Hobel revision as `hobel`. If your app extends into the title bar, pass `TitleBar::chrome()` to `App::titlebar` or `WindowSpec::titlebar`.

```rust,no_run
use hobel::{App, AppSpec, ColorScheme, Cx, El, col, text};
use hobel_fluent::{Button, ButtonAppearance, FluentTheme, TitleBar};

fn view(count: &u32, cx: &mut Cx<u32>) -> El {
    let theme = FluentTheme::for_window(cx);
    let add = Button::new("add", "Add")
        .appearance(ButtonAppearance::Primary)
        .build(&theme, |count: &mut u32, _| *count += 1);

    col().w_full().h_full().fill(theme.canvas())
        .child(TitleBar::new("header", "Counter").trailing(add).build(cx, &theme))
        .child(text(format!("Count: {count}")).font(FluentTheme::BODY).color(theme.text()))
}

App::new(AppSpec::new("Counter", (420.0, 240.0), || 0_u32, view))
    .color_scheme(ColorScheme::System)
    .titlebar(TitleBar::chrome())
    .run();
```

`FluentTheme::from_context` follows the current window's light, dark, accent and contrast settings. Hobel follows the applied Windows accent. Call `theme.apply_caption(cx, active)` for neutral caption glyphs and accent fills on minimize, maximize and restore hover or press. Close uses Windows red. Field Notes uses the window's activation callback to dim inactive captions. Use the resolved theme in the version of any memo that captures it. Applications can set a brand color and its paired text color with `with_accent`. A system contrast palette takes precedence. The type ramp uses Hobel’s app sans slot, so a host app can supply its preferred typeface for the entire workspace.

| Component | Use |
| --- | --- |
| `TitleBar` | Window drag regions and host caption reservations, with leading, center, and trailing slots |
| `NavigationView`, `PaneMode`, `NavigationItem` | Responsive pane, rail and menu layout with one scrolling viewport and stable destination keys |
| `SettingsRow` | A wrapping row with either a trailing control or a single full-row action |
| `Panel` | A themed surface for related content |
| `SearchBox` | Window or page search using a Hobel text model |
| `SuggestingSearchBox`, `SearchSuggestions`, `QuerySearchResults` | Reusable search for a title-bar slot or a page, with keyboard navigation and query-bound results |
| `Button` and `Switch` | Actions and two-state preferences with keyboard and accessibility behavior |
| `Field`, `Label`, `InfoLabel` | Visible field names, required markers, helper text, validation and supplemental help |
| `TextBox`, `TextArea`, `PasswordBox` | Single-line, multiline and secure editing with Fluent focus and validation |
| `NumberBox`, `SpinButton` | Typed numeric values and optional stepping on one Kit model |
| `BreadcrumbBar`, `BreadcrumbItem`, `BreadcrumbOverflow` | A named path with directional separators, an overflow menu for ancestors, and a current heading |
| `TabBar`, `TabItem`, `TabActivation` | Accent-marked tabs with automatic or manual activation, roving focus and an associated panel |
| `controls::Checkbox`, `RadioGroup`, `RadioItem`, `Slider` | Accent-filled checked and mixed states, exclusive selection and keyboard-adjustable ranges |
| `controls::Select`, `Combobox` | A dropdown for fixed choices and a fuzzy-search picker with a committed option. Try **Progress units** or **Open a note**. |
| `EditableChoice`, `EditableChoiceState` | Editable ComboBox, AutoSuggestBox and TagPicker for app-owned values and suggestions |
| `CalendarView`, `controls::DateField`, `DatePicker` | Inline month grid and segmented date entry sharing civil dates, keyboard navigation and date limits |
| `TimePicker`, `TimePickerState` | Segmented time entry with an anchored draft picker, hour-cycle selection and minute increments |
| `ColorPicker`, `ColorPickerState` | Spectrum, named swatches, RGB or HSV channels, hex entry and an optional opacity field |
| `RatingControl`, `RatingState` | Editable or display-only star ratings with whole or half-star steps, a configurable maximum and optional clearing |
| `TreeView`, `controls::TreeItem`, `FileTree` | Expandable, virtualized hierarchy. Use `cascade_checks()` for checked, mixed, and unchecked subtrees. |
| `ListRow`, `controls::List`, `ListItem` | Fluent row content with Kit list layout and stable item identity |
| `Table`, `DataGrid` | Read-only tabular data and interactive grids over Kit's virtualized table |
| `MenuButton`, `SplitButton`, `CompoundButton` | Command menu, default action with alternatives, and action with supporting text |
| `FluentScope` | Explicit accent, surface, density and elevation for a subtree and its overlays |
| `FluentTransition`, `FluentTheme::selection_motion`, `FluentTheme::page_motion` | Shared transitions for overlays and disclosure, and motion for selection feedback and page layout. The presets follow reduced motion and forced colors. |
| `Tag`, `TagGroup` | Informational labels, selectable tags and removable filters with predictable focus |
| `controls::SortableList`, `SortableGroup`, `SortableItem` | Pointer and keyboard reorder with insertion feedback and edge scrolling |
| `FileDropZone` | Desktop file drops with an explicit operation and a declared set of file extensions |
| `controls::Progress`, `ProgressRing` | Linear progress, a determinate circular arc, or a spinning ring for an unknown duration |
| `controls::Badge`, `Divider` | Neutral, accent and subtle status labels, and horizontal or vertical separators |
| `Tooltip` | Plain-text help on pointer hover and keyboard focus. Build it around the target. |
| `Popover`, `Flyout` | Anchored content with light dismissal. Flyout takes focus and can host nested flyouts. |
| `TeachingTip` | Supplemental guidance anchored to an existing control, with dismiss and an optional action |
| `Drawer` | Inline or modal side panel with a scrollable body, fixed header, and optional footer |
| `Skeleton`, `Spinner` | Line, circle and rectangle placeholders with an optional synchronized pulse, and a circular indicator for unknown progress |
| `Carousel`, `CarouselSlide`, `CarouselState` | Keyboard and pointer slide navigation, position announcements and optional pausable rotation |
| `Image`, `Icon`, `Text`, `Link` | Alternate text and image fallback, named or decorative symbols, typography roles and wrapped navigation links |
| `Avatar`, `Persona`, `AvatarGroup`, `Presence` | Pictures or initials, identifying text, labeled presence and a keyboard-accessible contributor overflow menu |
| `Expander`, `Accordion`, `AccordionItem`, `AccordionState` | Settings-style disclosure and single-open or multi-open sections with lazy panel content |
| `Card`, `Divider` | Preview, header, body and footer slots, plus horizontal or vertical separators with optional inset |
| `InfoBar`, `MessageBar`, `NoticeIntent` | Inline informational, success, warning and error messages with optional action and close button |
| `Toaster`, `ToastQueue`, `ToastNotice` | Window notification stack with optional action, dismissal and expiry paused by hover or focus |
| `InfoBadge` | Dot, icon and count indicators that describe a named destination |
| `MenuBar`, `CommandBar`, `Toolbar`, `Ribbon` | Application menus, adaptive commands, scoped tools and tabbed command groups backed by one Kit `CommandSet` |
| `controls::Menu`, `MenuItem`, `context_menu`, `Dialog` | Commands and modal confirmation. Mount the overlay layer at the window root. |
| `icons::IconSet` | Look up a size-specific name such as `home_20` in Regular or Filled and render it with `symbol`. Add `icons::ICON_FONTS` to `AppSpec::fonts`. |

Put the `Toaster` in the window’s overlay layer and call `ToastQueue::poll` from `AppSpec::poll`. An action makes a toast persistent by default. Set `duration` after `action` to give it a timeout, or keep it dismissible so it can be closed without using the action.

Build Kit-backed controls with `theme.kit(dark)`. Use `FluentTheme::for_window(cx)` to apply a pointing hand to the window’s enabled press targets. The showcase also demonstrates title-bar autosuggestions, an adaptive icon rail and a second native window. The [component backlog](../../BACKLOG.md) covers extracting those compositions and the remaining specialized controls.

Compose a labeled editor by handing the field binding to the input builder.

```rust
use hobel::TextEdit;
use hobel_fluent::{Field, FluentTheme, TextBox, controls::TextInput};

struct Form { title: TextEdit }
fn title_field(form: &Form, theme: &FluentTheme, dark: bool) -> hobel::El {
    let kit = theme.kit(dark);
    Field::new("title", "Title")
        .required(true)
        .helper("Printed on the cover.")
        .build(theme, &kit, |binding| {
            TextBox::build(
                TextInput::new(&form.title).width(None).on_edit(|s: &mut Form| &mut s.title),
                theme,
                &kit,
                Some(binding),
            )
        })
}
```

Initialize a password model with `TextEdit::secure()`. The reveal button changes the visible text while Hobel Edit continues to protect copied and accessible data. Secure fields allow paste and keep IME composition disabled.

Keep title-bar actions compact and provide an in-content location for wider groups on narrow windows. Use `TitleBar::direction` with the app's layout direction and `hobel::labels::set_direction` for the window caption direction. Where the platform keeps a native title bar, the component appears as an in-app header. To see the contrast palette without changing your OS settings, launch the example with `HOBEL_CONTRAST=desert` or `HOBEL_CONTRAST=night-sky`.
