# Rune Fluent

Run the Field Notes showcase to try a Fluent desktop workspace.

```sh
cargo run -p rune-fluent --example gallery
```

![Field Notes on Windows with recent notes, collections and reading preferences](../../.project/plans/0004-fluent-ui/evidence/running/windows-overview.png)

[Compare the running app with the approved designs](../../.project/plans/0004-fluent-ui/evidence/running/index.html).

Create and edit a note, find it with **Search notes**, and use **Archive note** and **Restore note** to move it between collections. **Preferences** changes list density and the editor’s word count. **Components** demonstrates buttons and switches with actions on the same workspace. Demo data lives in memory for the session.

At desktop widths the app places search in the custom title bar and uses a side navigation pane. Below 1000 points the pane becomes a rail. Below 720 points a labeled Menu opens the destinations and the same search field moves below the title bar. Typing searches active and archived notes over the current page. Up and Down select a suggestion, Enter opens it, and Escape dismisses it. Tab moves between controls. Enter or Space activates buttons and switches. On Windows, the window uses Rune’s system-integrated caption controls.

Try the native Mica backdrop with `cargo run -p rune-fluent --example gallery -- --mica`. The window uses a solid canvas when the backdrop is unavailable, the window is inactive, or contrast and transparency preferences call for solid surfaces.

## Use it in an app

Add `rune-fluent` from the same Rune revision as `rune`. If your app extends into the title bar, pass `TitleBar::chrome()` to `App::titlebar` or `WindowSpec::titlebar`.

```rust,no_run
use rune::{App, AppSpec, ColorScheme, Cx, El, col, text};
use rune_fluent::{Button, ButtonAppearance, FluentTheme, TitleBar};

fn view(count: &u32, cx: &mut Cx<u32>) -> El {
    let theme = FluentTheme::from_context(cx);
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

`FluentTheme::from_context` follows the current window's light, dark, and contrast appearance. Use the resolved theme in the version of any memo that captures it. Applications can set a brand color and its paired text color with `with_accent`. A system contrast palette takes precedence. The type ramp uses Rune’s app sans slot, so a host app can supply its preferred typeface for the entire workspace.

| Component | Use |
| --- | --- |
| `TitleBar` | Window drag regions and host caption reservations, with leading, center, and trailing slots |
| `PaneMode` | Responsive pane, rail and menu layout with one scrolling viewport |
| `SettingsRow` | A wrapping row with either a trailing control or a single full-row action |
| `NavigationItem` | Named navigation action with a current-page indicator and compact icon mode |
| `Panel` | A themed surface for related content |
| `SearchBox` | Window or page search using a Rune text model |
| `Button` and `Switch` | Actions and two-state preferences with keyboard and accessibility behavior |

Keep title-bar actions compact and provide an in-content location for wider groups on narrow windows. Use `TitleBar::direction` with the app's layout direction and `rune::labels::set_direction` for the window caption direction. Where the platform keeps a native title bar, the component appears as an in-app header. To see the contrast palette without changing your OS settings, launch the example with `RUNE_CONTRAST=desert` or `RUNE_CONTRAST=night-sky`.

The [research and implementation plan](../../.project/plans/0004-fluent-ui/plan.md) records the Microsoft references, current coverage, and platform verification.
