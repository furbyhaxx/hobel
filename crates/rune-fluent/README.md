# Rune Fluent

Run the example to try a Fluent window header and action buttons.

```sh
cargo run -p rune-fluent --example gallery
```

The example opens **Field Notes**. **New note** increments the count and **Clear** resets it. Use Tab to move between the available actions and Enter or Space to activate them. On Windows, hover over Maximize to open Snap Layouts where supported.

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

`FluentTheme::from_context` follows the current window's light, dark, and contrast appearance. Use the resolved theme in the version of any memo that captures it. The first palette uses a fixed blue brand color and Rune's app sans family.

Keep title-bar actions compact and provide an in-content location for wider groups on narrow windows. Use `TitleBar::direction` with the app's layout direction and `rune::labels::set_direction` for the window caption direction. Where the platform keeps a native title bar, the component appears as an in-app header. To see the contrast palette without changing your OS settings, launch the example with `RUNE_CONTRAST=desert` or `RUNE_CONTRAST=night-sky`.

The [research and implementation plan](../../.project/plans/0004-fluent-ui/plan.md) records the Microsoft references, current coverage, and platform verification.
