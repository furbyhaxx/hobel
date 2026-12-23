# Hobel

A native GPU-rendered Rust UI framework for macOS, Windows, Linux, Android, iOS, and the web, with its own renderer, text, layout, and springs.

Every app can run headlessly, so an agent can render to PNG, dump the element tree, and drive it with scripted input.

<p align="center">
  <a href="demo/hobel.mp4">
    <img src="demo/hobel-poster.png" alt="Hobel in motion: real apps, hobel-kit components and GPU effects" width="100%">
  </a>
</p>

<p align="center">
  <img src="demo/opencode/session-top.png" alt="A coding agent app built with Hobel" width="100%">
</p>

<p align="center">
  <img src="demo/light/chat.png" alt="Lit chat interface" width="49%">
  <img src="demo/kit/diff-split-dark.png" alt="Split diff component" width="49%">
</p>
<p align="center">
  <img src="demo/fx/liquid-metal.png" alt="Liquid metal effect" width="49%">
  <img src="demo/settings-dark.png" alt="Settings window" width="49%">
</p>

```rust
fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    let label = text(if s.on { "Lights on" } else { "Lights off" })
        .font(type_::TITLE).color(t.text);
    let knob = el().key("knob").size(18.0, 18.0).radius(9.0).fill(t.knob)
        .absolute(if s.on { 18.0 } else { 2.0 }, 2.0);
    let switch = el().key("switch").role("switch").label("Lights").checked(s.on)
        .focusable(true).size(38.0, 22.0).radius(11.0)
        .fill(if s.on { tok::accent(0, true) } else { t.control_off })
        .motion(motion::SNAPPY)
        .on_press(|s: &mut State| s.on = !s.on)
        .child(knob);
    col().w_full().h_full().center().gap(16.0).fill(t.bg).child(label).child(switch)
}
```

## Quick start (`hobel` / `cargo hobel`)

```sh
cargo install --git https://github.com/furbyhaxx/hobel --branch dev hobel-cli
hobel create my-app
cd my-app
hobel run
```

`hobel create` writes a small finished app for desktop, phone, tablet and web: sidebar or tab bar, list and detail, forms, saving, dark mode, icon and tests. Swap its content for yours. `hobel run` reloads it while you edit. `hobel review` renders every screen on every device, light and dark, and lists what is cut off, too small or hard to read:

<p align="center">
  <img src="demo/starter.png" alt="The app hobel create writes, on phone, tablet and desktop in light and dark" width="100%">
</p>

Common workflows:

- `hobel run` — desktop window with guarded live function-body hot patching (or watch-and-restart fallback).
- `hobel run --mobile` — desktop mobile preview (`phone` 390×844 or `tablet` 820×1180, touch, `F8` soft keyboard).
- `hobel run -d web --open` — watch-rebuild WebAssembly and serve on the built-in localhost server.
- `hobel run -d android` — build, install, launch APK, and stream `Hobel` logs.
- `hobel build <desktop|web|apk|aab|macos|ios|ipa> --release` — build release artifacts driven by `Hobel.toml`.
- `hobel review` — picture every screen on phone, tablet and desktop, and check layout, contrast and touch targets.
- `hobel screenshot -o preview.png --tree` — render a headless PNG and dump the element tree.
- `hobel inspect --ui` — pick elements in a captured window, preview fills and inspect frame costs. [Connect to a running app](crates/hobel-cli/README.md#inspect-a-running-app).
- `hobel inspect --screenshot live.png` — capture a running debug app. Inspect its tree with `--snapshot` or drive it with `--tap`, `--type`, and `--script`. [Set up the inspector](crates/hobel-cli/README.md#inspect-a-running-app).
- `hobel check --audit`, `hobel test`, `hobel doctor`, `hobel devices` — verify pins, performance rules, tests, and toolchains.

Every command also works as `cargo hobel <command>`. See [`crates/hobel-cli/README.md`](crates/hobel-cli/README.md) for the full command and `Hobel.toml` reference.

From a checkout, run `cargo run -p hobel-fluent --example gallery` to explore the [Fluent controls](crates/hobel-fluent/README.md) in a working notebook app.

## Use it with your agent

Install the skills once, then ask for an app in one sentence:

```sh
hobel skill install --global
```

> Build me a habit tracker with Hobel. Use the `hobel` skill.

The skill turns the sentence into screens, starts from the app `hobel create` writes, and works through `hobel review` until the pictures look right. `hobel create my-app --with-skill` puts the skills into the project instead. OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI and GitHub Copilot find them by themselves.

Here are two apps an agent built from short prompts with the skill. Both run in Chrome with sample data. The phone library puts the current book and Resume first. The desktop chat keeps the conversation list beside the messages.

<img src="demo/agent-apps.png" alt="An audiobook shelf on a phone in light mode and a three-column team chat on desktop in dark mode" width="100%">

| Skill | For |
|---|---|
| `hobel` | Every app: from the idea to screens, data, tests and builds. Start here. |
| `hobel-mobile` | Android, iOS and Wear OS: gestures, system features, APK, AAB and IPA. |
| `hobel-fluent` | Windows-style desktop apps with Fluent 2 controls. |
| `hobel-islands` | IDE-style workbenches in the JetBrains Islands look. |
| `hobel-graphics` | Shaders, effects, light, drawing, video and camera. |
| `hobel-preview` | Clickable designs from TSX, without compiling. |
| `hobel-performance` | Stutter, slow starts, memory and battery. |

## Add it manually to `Cargo.toml`

```toml
[dependencies]
hobel = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev rev>" }

[patch.crates-io]
winit = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev rev>" }
sctk-adwaita = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev rev>" }
parley_engine = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev rev>" }
wgpu-hal = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev rev>" }
naga = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev rev>" }
accesskit_windows = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev rev>" }
accesskit_macos = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev rev>" }
accesskit_atspi_common = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev rev>" }
accesskit_unix = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev rev>" }
accesskit_android = { git = "https://github.com/furbyhaxx/hobel", rev = "<dev rev>" }
```

Pin a `dev` commit (`dev` is fast-forward-only and never rewritten). Cargo does not inherit `[patch.crates-io]` from dependencies, so place those entries in your workspace root `Cargo.toml` at the same URL and `rev`, and verify with `hobel check --pins-only` (or `python3 scripts/check_hobel_pins.py`).

On Windows, the default MSVC toolchain (`x86_64-pc-windows-msvc`) needs only the Visual Studio C++ build tools rustup asks for. For `x86_64-pc-windows-gnu`, install [MSYS2](https://www.msys2.org) `mingw-w64-ucrt-x86_64-binutils` and put `C:\msys64\ucrt64\bin` on `PATH` ([rust-lang/rust#140704](https://github.com/rust-lang/rust/issues/140704)).

[Framework Docs](crates/hobel/README.md) · [CLI & `Hobel.toml`](crates/hobel-cli/README.md) · [Components](crates/hobel-kit/README.md) · [Android](ANDROID.md) · [iOS](IOS.md) · [Web](WEB.md) · [Examples](examples) · [Changelog](CHANGELOG.md)

MIT License. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for third-party assets bundled in Hobel.

## Credits

Thanks to [anomalyco/rune](https://github.com/anomalyco/rune) for the foundation Hobel builds on, and to the authors of `@anomalyco/site` for the original docs styles and highlighter.
