# AGENTS.md — hobel-image

Content-addressed image decoding, ICC-to-sRGB colour management, linear-light mip generation, shelf pixel atlas, animated images, SVG/AVIF codecs, and OS app icon rasterization.

## Layout
- `src/image.rs`, `src/decode.rs`, `src/header.rs`, `src/limits.rs`, `src/cache.rs`: decoding, dimension/byte limits, content-addressed cache.
- `src/icc.rs`, `src/mips.rs`, `src/gzip.rs`: ICC profile conversion, linear-light mips.
- `src/animated/`, `src/avif/`: animated image playback and AVIF codec.
- `src/app_icon.rs`, `src/freedesktop.rs`: OS application icon lookup/rasterization.
- `src/from_url.rs`, `src/from_url.js`: web image loading bridge.

## Features
- `png` (default), `svg`, `avif`.

## Integration & invariants
- Dependencies: `hobel-core`. Users: `crates/hobel`, `crates/hobel-text`, `crates/hobel-media`.
- Decode jobs run off the UI thread via `hobel_core::task::spawn`; never decode synchronously on the UI thread during frames.
- Bound every cache in both entry count and decoded pixel bytes (not compressed input bytes).
- Don't break `--no-default-features` or individual codec feature combinations (`png`, `svg`, `avif`).
