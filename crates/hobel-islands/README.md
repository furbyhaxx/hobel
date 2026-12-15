# hobel-islands

Use `hobel-islands` to style Hobel Kit controls with a dark workbench palette (`JetBrainsDark`, `DeepNavy` or `CoolSlate`). Resolve the theme at the window root on each view pass:

```rust
use hobel::{Cx, El, col};
use hobel_islands::{IslandsDensity, IslandsPalette, IslandsScope, IslandsTheme};
use hobel_kit::{Button, ButtonVariant};

fn view(_: &(), cx: &mut Cx<()>) -> El {
    let theme = IslandsTheme::new(IslandsPalette::DeepNavy).for_window(cx);
    let tools = IslandsScope::new(theme).density(IslandsDensity::Compact);
    let kit = tools.kit();
    col().fill(theme.tokens().frame)
        .child(Button::new("Back").variant(ButtonVariant::Outline).build(&kit))
        .child(Button::new("Apply")
            .part_style(tools.theme().filled_button_part_style(&kit))
            .build(&kit))
}
```

Pass the same scope to a trigger and its popup. Use `kit.scroll_bar(viewport)` for a matching scrollbar and `icons::lookup("sidebar_left")` for a workbench icon. The catalog reuses `hobel-icons` Lucide vectors and adds original command, layers and branch glyphs.

Use the theme’s `spring`, `animation` and `transition` methods with an `IslandsTransition` role. They return instant policies when reduced motion or forced colors are active. Forced colors also take precedence over subtree palettes.

```sh
cargo test -p hobel-islands
```
