---
name: "hobel"
description: "Build finished-looking cross-platform apps in Rust with Hobel: one codebase for desktop (Linux, macOS, Windows), phone, tablet, web and Android/iOS. Covers turning a vague app idea into screens, `hobel create`, the hobel-kit screen blocks (Brand, Scaffold, Screen, ListGroup, ListDetail, Modal), icons, saving, HTTP, media, `hobel review` screenshots on every device, tests, and web/APK builds. Use whenever creating, designing, changing, fixing or checking a Hobel app or anything that depends on hobel, hobel-kit or hobel-cli, including Hobel.toml, [patch.crates-io] pins, theming, layout, overlays, accessibility and TestApp. Load it first; sibling skills go deeper: hobel-mobile, hobel-fluent, hobel-islands, hobel-graphics, hobel-preview, hobel-performance."
license: "MIT"
compatibility: "OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, GitHub Copilot"
metadata:
  version: "2.0.0"
  created: "2026-12-13T20:48:00+01:00"
  updated: "2026-12-23T17:00:00+01:00"
  verified: "2026-12-23"
  owner: "hobel"
  delete-when: "Hobel ships built-in compiler/LSP guidance that supersedes this skill."
  keywords: "hobel,hobel-kit,hobel-cli,rust,ui,app,desktop,android,ios,web,wasm,phone,tablet,design,review"
---

# Build an app with Hobel

`hobel create` writes a finished small app: sidebar on wide windows, tab bar on phones, list and detail, forms, saving, dark mode, tests and pictures of every state. Your job is to turn it into the app that was asked for. Don't start from an empty view, and don't rebuild what it already does.

Work in this order. Steps 1 to 3 make it right, step 4 proves it.

## 1. Decide what the app is

A vague request is normal. Make reversible design choices yourself. Record the following seven decisions in the app's `README.md`. Ask before doing anything that needs access to a real account or service.

1. **Person and moment.** One sentence: who opens it, when, to do what.
2. **The thing.** The noun the app is about (habit, server, book) and its 3 to 6 fields.
3. **Destinations.** Two to four. The first answers the question people open the app with; the last is usually Settings.
4. **Main action.** One verb and noun: "Add habit". It becomes `primary_action`.
5. **What makes it worth opening twice.** A streak, a total, a chart, "continue where you left off". It goes on the first screen.
6. **Look.** A hue that fits the subject, corners (`Sharp` tools, `Soft` most apps, `Round` friendly), and one icon as the mark. Never keep the starter's green and sprout.
7. **Data.** What stays on the device and what comes from a server. Build the real client. Use sample data in scenes and a real connect screen at launch. Never search other projects, preferences, logs or session history for credentials. Test with a local fixture or a test account the user explicitly supplied for this purpose.

## 2. Turn the starter into it

```sh
command -v hobel || cargo install --git https://github.com/furbyhaxx/hobel --branch dev hobel-cli
hobel create my-app          # desktop, Android, web and iOS; --platforms narrows it
cd my-app && hobel review    # builds, then writes pictures to target/hobel-review/
```

Read `src/` once. Change these files together, then compile with `hobel review`. Use `cargo check` for a quick compiler pass when you don't need pictures.

| File | What you do |
| --- | --- |
| `src/model.rs` | Your thing, its fields, the questions screens ask. Write `sample()` with 6 to 12 believable entries: real names, dates, long and short text. No "Item 1", no lorem ipsum. |
| `src/app.rs` | `Tab`, `Sheet` and `State`; one method per user action. |
| `src/theme.rs` | Name, id, `BRAND` hue and corners, mark, category icons and colours. |
| `src/ui/*.rs` | One file per screen, from the blocks below. Delete the starter's plans. |
| `src/ui/mod.rs` | Destinations, and `SCENES`: each screen, an open detail, each form, the empty state, loading and error if there are any. |
| `src/tests.rs` | Write and run the main flow as soon as the first screen works. Keep the accessibility test over all scenes. |

Pick blocks by what the screen is for. Signatures are in [api-index.md](references/api-index.md), complete screens in [recipes.md](references/recipes.md).

| The screen shows | Use |
| --- | --- |
| Any screen | `Screen::new(key, title)` with `.subtitle` `.action` `.toolbar`; `.narrow()` for forms and settings, `.wide()` for boards and tables, `.fixed()` when the content scrolls itself |
| An overview | `a.tiles(k, [StatTile::new("Spent", amount), …])` measures values before choosing columns. Pass unbuilt tiles. Use `a.grid(360.0, [list, chart])` for built cards. |
| Things to open | `ListDetail` with `ListGroup` and `ListTile`: icon badge, title, subtitle, trailing; `.control(checkbox)` when a row is also ticked off, `.selected(..)` beside its detail, `.wrap()` for long text |
| Pictures to browse | `a.grid(150.0, cards)` with covers |
| A form or a question | `Modal` with `Field`s; it is a dialog on wide windows and a sheet on phones, and Return saves. `.destructive(..)` instead of `.primary(..)` asks before something that can't be undone |
| A conversation, log or terminal | `Screen::fixed()`, a scroll area that sticks to the bottom, a composer under it |
| Nothing yet, no match, no connection | `EmptyState` with an icon, one sentence and the action that helps |
| Waiting | `Skeleton` rows in the shape of the content, not a lone spinner |
| "Done", "Deleted, Undo" | `ToastQueue`, handed to `Scaffold::toasts`, which keeps the cards clear of the main button and the bars |

## 3. Rules that make it look finished

- **Colours, sizes and type come from `k`.** No hex, `rgb` or font size in a screen: `k.c.*`, `k.ty.*`, `k.radius.*`. Category colours live in `theme.rs`.
- **Icons come from `hobel_icons`.** All names are in the API index. Never use emoji, Unicode symbols (`✓ → ⚙ ×`) or letters as icons. Destinations, list rows, empty states and main buttons have one.
- **One primary button per screen.** Everything else is `.quiet()`, a default button or a row. Deleting is `.destructive()` or offers Undo.
- **Never ask which platform it is.** Ask `Adaptive` for room (`a.is_compact()`, `a.columns(..)`). A wide window shows more at once: list beside detail, cards side by side. It is never a stretched phone.
- **Spacing is 4, 8, 12, 16, 24 or 32.** `Screen`, `Section` and `ListGroup` already space their content; add no padding around them.
- **Every state is designed:** empty, one entry, many, long text, loading, failed. Each gets a scene.
- **Words are the app's:** "Add habit", "3 of 5 done today", "Tomorrow, 07:30". No "Submit", "Item", "Data", raw timestamps, ids or enum names. Errors say what happened and what to do.
- **Everything visible works.** No dead buttons, no "coming soon", no fake values. Cut a feature rather than fake it.
- **Name every icon button.** Use `.label("Add habit")` or `.help("Add habit")` for a tooltip too. With both, the label names the action and help gives extra detail. Give custom pressables `.role("button").label(..)`.
- **Leave room for fingers.** Allow at least 44 pt per segment on touch devices, plus padding on the container. If the choices don't fit, use wrapping chips or `Select`. A `Button::new("Save")` already has a name. Handlers outlive the view: move an owned id into the closure and look up the item in `s`.

Run `cargo test --lib` before taking pictures. Start at launch, tap the main action, submit the form, and check where the result appears. Use the accessible names from the screen, including counts and subtitles. When a selector misses, read its candidate list. Scroll to an offscreen action before tapping it. Test Back and Undo where available. A scene that opens directly on the result can't prove the action works.

## 4. Review until it is right

```sh
hobel review                       # all scenes on phone, tablet and desktop, light and dark
hobel review --scenes today,plan   # only these, while fixing
```

1. Fix every error it lists, then every warning you can't justify.
2. **Open each `target/hobel-review/sheet-*.png` with your image tool and look.** The checks don't see ugly. If you can't open images, read `report.md` and the `*.json` trees.
3. For each sheet, answer honestly:
   - Is it clear within two seconds what the screen is for and what to press?
   - Does the desktop use its width, and does the tablet?
   - Is anything cut off, overlapping, misaligned, lonely in a corner or stretched?
   - Does it look like this app, or like the starter with other words?
   - Would you show it to the person who asked?
4. Fix and repeat. Expect three rounds. Stop when a round finds nothing.

Then prove the rest:

```sh
hobel test
hobel screenshot --example icon -o assets/icon.png   # the app icon, from theme.rs; look at it
hobel build web                                      # target/web
hobel build apk                                      # needs the Android SDK; `hobel doctor --android` says what is missing
```

Report what works, what you decided, and anything you could not check.

The review matrix simulates sizes and themes. It can't prove a native keyboard, Back gesture, browser or media backend works. Exercise the main flow on the requested targets and name the ones you couldn't run.

## Look it up, don't search for it

Reading the framework's source costs more than it gives. These cover it:

| You need | Read |
| --- | --- |
| A type, builder method, token or icon name | [api-index.md](references/api-index.md) |
| A chat, library, player, HTTP request, pictures, long list, loading and errors | [recipes.md](references/recipes.md) |
| CLI flags, `Hobel.toml`, version pins, live reload | [setup-and-cli.md](references/setup-and-cli.md) |
| How state, layout, overlays, tasks and timers work | [core-architecture.md](references/core-architecture.md) |
| Motion, theming beyond `Brand`, more components, i18n | [ui-ux-craft.md](references/ui-ux-craft.md) |
| Tests, screenshots, scripts, the live inspector | [verification.md](references/verification.md) |
| Windows, menus, trays, title bars, shortcuts | [platform-desktop.md](references/platform-desktop.md) |
| Browser limits and storage | [platform-web.md](references/platform-web.md) |
| Camera, notifications, widgets, signing, Wear OS | skill `hobel-mobile` |
| Windows-style or JetBrains-style apps | skills `hobel-fluent`, `hobel-islands` |
| Shaders, effects, canvas, video | skill `hobel-graphics` |
| Clickable design rounds without compiling | skill `hobel-preview` |
| Stutter, slow start, memory | skill `hobel-performance` |

## Mistakes that cost the most

1. **Slow work in a handler or a view freezes the app.** Files, requests and parsing go through `hobel::task::spawn`, `ehttp` or a `serve` queue like `store.rs`, and land with `AppHandle::update`. Start them from `on_ready`.
2. **A scroll area with no height collapses to nothing.** Every column above it needs `.min_h(0.0)` and a height or `.grow(1.0)`. `Screen` does this for you.
3. **Overlays belong to the window.** Mount `Modal`, `Menu` and `Select` with `.mount(k, cx)` from the shell, never inside a card.
4. **Keys must be unique and stable.** Use the thing's id (`format!("habit-{id}")`), never its position.
5. **Lists past a few hundred rows** use `virtual_rows`; see the recipes.
6. **`std::fs`, sockets and threads don't exist on the web.** Use `Prefs`, `ehttp` and `hobel::task`. A feature the browser can't have says so on its screen, and the rest still works.
7. **Every `[patch.crates-io]` line in `Cargo.toml` keeps the same source and `rev` as `hobel`.** `hobel check --pins-only` verifies it.
8. **`poll` returns true only when something visible changed.** Otherwise the app draws forever and drains the battery; `hobel audit --strict` finds this and other slow patterns.
