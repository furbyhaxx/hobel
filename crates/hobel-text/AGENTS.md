# AGENTS.md — hobel-text

GPU-free text shaping, layout, system font discovery, glyph rasterization, Windfoil/Slug outline filling, and vector icon rendering.

## Layout
- `src/fonts.rs`, `src/fonts/`: font discovery, embedded fonts (`embedded-fonts`), system font backends (`macos`, `windows`, `fontconfig`, `android/`).
- `src/layout.rs`, `src/layout/`, `src/measure.rs`, `src/measure/`, `src/paragraphs/`, `src/block.rs`, `src/positioned.rs`, `src/direction.rs`: Parley shaping, wrapping, two-tier shape/rewrap cache, bidi.
- `src/raster.rs`, `src/raster/`, `src/atlas.rs`, `src/atlas/`, `src/outline.rs`, `src/outline/`: CoreGraphics/DirectWrite/FreeType/swash rasterization, R8 glyph atlas, banded quadratic outlines (`Windfoil`).
- `src/icon.rs`, `src/icon/`: vector icon stroking using vendored `vendor/tiny-skia-path`.

## Features
- `embedded-fonts`, `segmenter-dictionaries`, `png`, `svg`.

## Integration & invariants
- Dependencies: `hobel-core`, `hobel-image`, `hobel-motion`, and direct path dep `vendor/tiny-skia-path` (not a `[patch.crates-io]` override). Users: `crates/hobel-edit`, `crates/hobel`.
- `vendor/parley_engine` patch applies here; check `vendor/AGENTS.md` before changing layout internals.
- Keep font discovery non-blocking on the UI thread (prewarm/async fallback jobs).
- Cross-update: changing glyph atlas format or Windfoil outline band layout -> update `crates/hobel/src/shaders/outline.wgsl` and `crates/hobel-ref`.
