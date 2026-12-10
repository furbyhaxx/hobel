# hobel-icons

A lean, `#![forbid(unsafe_code)]` catalog of 196 curated [Lucide](https://lucide.dev) vector icons packaged as `pub static` `hobel_text::Icon` constants for Hobel apps.

## Usage

Add `hobel-icons` to your app's `Cargo.toml`, then pass any icon directly to `hobel::icon`:

```rust
use hobel::icon;
use hobel_icons::{HOME, PLAY, SEARCH, SETTINGS};

let el = icon(&PLAY, 20.0);
```

All icons are re-exported flat at the crate root and also grouped by category modules (`nav`, `media`, `editor`, `files`, `system`). `hobel_icons::ALL` lists every icon in the catalog for galleries and tests.

Every icon uses a 24×24 viewBox with 2 px rounded strokes in `currentColor`, so it inherits the element's foreground colour and scales cleanly through Hobel's monochrome icon atlas (including `El::icon_stroke_scale`).

## License & Attribution

Crate code is MIT-licensed. Icon paths are sourced from Lucide Icons v1.88.0 (ISC License, with Feather-derived icons under the MIT License); see `THIRD_PARTY_NOTICES.md` at the repository root.
