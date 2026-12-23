# hobel-ui

An early development build of **Hobel**, a GPU-rendered UI framework for Rust (macOS, Windows, Linux, and the web) with its own renderer, text shaping, layout, springs, and headless tooling.

> **Not affiliated with the Hobel programming language.** The `hobel` crate on crates.io is the Hobel scripting language; this crate is the Hobel UI framework from [furbyhaxx/hobel](https://github.com/furbyhaxx/hobel).

## Development snapshot notice

This is a pre-release snapshot (`{{VERSION}}`, commit `{{REV}}`). Public APIs change without notice. Pin the exact version with `=`.

**The supported way to use Hobel today is still pinning a git revision of `dev`** (see [the repository README](https://github.com/furbyhaxx/hobel)). That gives you daily fixes and keeps Hobel and its patches on the same revision.

## Building with `hobel-ui`

Because Cargo does not inherit `[patch.crates-io]` from dependencies, add `hobel-ui` and the matching patch entries at commit `{{REV}}` to your workspace root `Cargo.toml` (`winit` and `sctk-adwaita` must come from the same revision):

```toml
[dependencies]
hobel-ui = "={{VERSION}}"

[patch.crates-io]
wgpu-hal = { git = "https://github.com/furbyhaxx/hobel", rev = "{{REV}}" }
naga = { git = "https://github.com/furbyhaxx/hobel", rev = "{{REV}}" }
winit = { git = "https://github.com/furbyhaxx/hobel", rev = "{{REV}}" }
sctk-adwaita = { git = "https://github.com/furbyhaxx/hobel", rev = "{{REV}}" }
parley_engine = { git = "https://github.com/furbyhaxx/hobel", rev = "{{REV}}" }
accesskit_windows = { git = "https://github.com/furbyhaxx/hobel", rev = "{{REV}}" }
accesskit_atspi_common = { git = "https://github.com/furbyhaxx/hobel", rev = "{{REV}}" }
accesskit_unix = { git = "https://github.com/furbyhaxx/hobel", rev = "{{REV}}" }
accesskit_macos = { git = "https://github.com/furbyhaxx/hobel", rev = "{{REV}}" }
accesskit_android = { git = "https://github.com/furbyhaxx/hobel", rev = "{{REV}}" }
```

The library target is named `hobel`, so Rust code imports `use hobel::...;` directly:

```rust
use hobel::{AppSpec, Cx, El, col, text};

fn view(_: &(), _: &mut Cx<()>) -> El {
    col().w_full().h_full().center().child(text("Hello, Hobel"))
}

fn main() {
    hobel::run(AppSpec::new("Hello", (400.0, 240.0), || (), view));
}
```

On Linux, install `libxkbcommon-dev` and `libwayland-dev` (or distro equivalents). On Windows, the MSVC toolchain (`x86_64-pc-windows-msvc`) is recommended.

- Repository: <https://github.com/furbyhaxx/hobel>
- Framework guide: <https://github.com/furbyhaxx/hobel/blob/{{REV}}/crates/hobel/README.md>
- Site: <https://anoma.ly/team/hobel>
- License: MIT
