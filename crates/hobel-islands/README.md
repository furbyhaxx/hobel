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

When opening a drawer or sheet, call `tx.instant()` in the trigger handler if `theme.immediate_presence()` is true. This also stops the overlay host from fading. The [motion lab](examples/motion_lab.rs) shows the trigger, a shared bottom slot for permission and questionnaire docks, and a split editor. Append `-reduced` to any scene name to check it without travel.

```sh
cargo test -p hobel-islands
cargo run --profile perf -p hobel-islands --features hobel/tooling --example motion_lab -- --scene drawer --size 390x844 --touch
scripts/motion-audit/run.sh target/motion-audit islands
```
