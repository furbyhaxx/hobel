---
name: "hobel-fluent"
description: "Build Windows and desktop productivity apps in Fluent 2 style using crates/hobel-fluent on top of hobel and hobel-kit: FluentTheme, FluentScope, FluentDensity, FluentElevation, TitleBar with OS caption chrome, NavigationView (pane/rail/menu), MenuBar, CommandBar, Ribbon, DataGrid/Table, TreeView, CalendarView, TimePicker, ColorPicker, EditableChoice, RatingControl, Toaster/InfoBar, TeachingTip/Flyout/Drawer, and Windows 11 Mica/Acrylic backdrops with forced-colors support. Use on top of the hobel skill whenever building or styling a hobel-fluent app or Fluent 2 desktop UI."
license: "MIT"
compatibility: "OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, GitHub Copilot"
metadata:
  version: "1.0.0"
  created: "2026-12-13T20:48:00+01:00"
  updated: "2026-12-13T20:48:00+01:00"
  verified: "2026-12-13"
  owner: "hobel"
  delete-when: "hobel-fluent APIs materially change without refreshing this skill."
  keywords: "hobel,hobel-fluent,fluent2,windows,desktop,mica,acrylic,titlebar,navigation-view,datagrid,ribbon,forced-colors"
---

# Hobel Fluent (Fluent 2 Desktop Apps)

General Hobel state, layout, performance, and verification rules live in the `hobel` skill. Load this skill on top of `hobel` when building or styling Fluent 2 desktop workspaces with `crates/hobel-fluent`.

## Workflow

1. **Depend on `hobel-fluent` at the exact same Hobel `rev`** as `hobel` (keep `hobel-kit` default features off if importing directly; `hobel-fluent` wraps `hobel-kit::headless`).
2. **Resolve the window theme and caption chrome:**
   - Call `let theme = FluentTheme::for_window(cx);` (follows light/dark, Windows system accent, and forced-color high contrast; system contrast always wins over custom `with_accent`).
   - For custom text such as a search footer, pass a base style through `theme.scaled_text(FluentTheme::CAPTION)` once. Allow the layout to grow with the text.
   - Pass `.titlebar(TitleBar::chrome())` on `App` or `WindowSpec` when using `TitleBar`, and call `theme.apply_caption(cx, active)` so Windows caption glyphs and hover/press fills stay coherent.
   - Include the resolved theme version in any `hobel::memo` version key that captures it.
3. **Compose responsive Fluent desktop shells:**
   - Use `NavigationView` (`PaneMode`, `NavigationItem`) for adaptive wide pane -> `< 1000 pt` rail -> `< 720 pt` labeled Menu + below-title-bar search.
   - Use `TitleBar` slots (leading/center/trailing), `SuggestingSearchBox`, `MenuBar`, `CommandBar`/`Toolbar`, `Ribbon`, `BreadcrumbBar`, and `TabBar`.
   - Use `FluentScope` when overriding accent, surface, density, or elevation on a subtree and pass the **same** resolved scope to its trigger, popover/flyout, and underlying Kit styling.
4. **Apply Fluent motion, backdrops, and contrast safely:**
   - Use `FluentTransition`, `FluentTheme::selection_motion`, and `FluentTheme::page_motion` (they automatically respect reduced motion and forced colors).
   - For Windows 11 Mica/Acrylic (`windows-system-material` feature), fall back to `theme.canvas()` when the backdrop is unavailable, the window is inactive, or transparency/contrast settings require solid surfaces.
5. **Verify visually across light, dark, narrow, wide, and forced-color modes:**
   - Reference `cargo run -p hobel-fluent --example gallery` and its named headless scenes (`--scene choices`, `pickers`, `ratings`, `commands`, `notifications`, `surfaces`, `identity`, `media`, `loading`, `loading-reduced-motion`, `fields`, `collections`, `overlays`, `overlays-reduced-motion`).
   - Run `cargo test -p hobel-fluent` and `hobel screenshot` / `hobel audit --strict`.

### Read on demand

| Task | Read |
| --- | --- |
| Complete `hobel-fluent` component map, `FluentScope`, form validation, pickers, tables, overlays, and Mica rules | [references/components-and-theming.md](./references/components-and-theming.md) |

## Minimal Fluent 2 app starter

```rust,hobel-skill-check
use hobel::{App, AppSpec, ColorScheme, Cx, El, col, text};
use hobel_fluent::{Button, ButtonAppearance, FluentTheme, TitleBar};

fn view(count: &u32, cx: &mut Cx<u32>) -> El {
    let theme = FluentTheme::for_window(cx);
    let add = Button::new("add", "Add")
        .appearance(ButtonAppearance::Primary)
        .build(&theme, |count: &mut u32, _| *count += 1);

    col()
        .w_full()
        .h_full()
        .fill(theme.canvas())
        .child(TitleBar::new("header", "Counter").trailing(add).build(cx, &theme))
        .child(
            col()
                .padding(20.0)
                .child(text(format!("Count: {count}")).font(FluentTheme::BODY).color(theme.text())),
        )
}

pub fn build_fluent_app() -> App<u32> {
    App::new(AppSpec::new("Counter", (480.0, 280.0), || 0_u32, view))
        .color_scheme(ColorScheme::System)
        .titlebar(TitleBar::chrome())
}
```
