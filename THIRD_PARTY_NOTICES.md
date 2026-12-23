# Third-Party Notices

Hobel incorporates the third-party assets and libraries listed below. Original copyright notices and license texts are preserved for attribution and redistribution compliance. Bundled fonts under `crates/hobel/assets/`, `themes/`, and `www/public/fonts/` and vendored packages under `vendor/` and `crates/hobel-highlights/vendor/` ship their own license files alongside those assets.

---

## 1. KaTeX Math Fonts (`crates/hobel-kit/assets/math/katex-fonts.pack.deflate`, feature `hobel-kit/math`)

Bundled from `ratex-katex-fonts 0.1.16` (origin: KaTeX, `https://github.com/KaTeX/KaTeX`). Verbatim notices and the full SIL Open Font License 1.1 text are shipped in `crates/hobel-kit/assets/math/FONT_NOTICE.txt` and `crates/hobel-kit/assets/math/OFL.txt`.

- **KaTeX Fonts** (20 TrueType faces with Reserved Font Names `KaTeX_*`: `KaTeX_AMS-Regular`, `KaTeX_Caligraphic-Bold`, `KaTeX_Caligraphic-Regular`, `KaTeX_Fraktur-Bold`, `KaTeX_Fraktur-Regular`, `KaTeX_Main-Bold`, `KaTeX_Main-BoldItalic`, `KaTeX_Main-Italic`, `KaTeX_Main-Regular`, `KaTeX_Math-BoldItalic`, `KaTeX_Math-Italic`, `KaTeX_SansSerif-Bold`, `KaTeX_SansSerif-Italic`, `KaTeX_SansSerif-Regular`, `KaTeX_Script-Regular`, `KaTeX_Size1-Regular`, `KaTeX_Size2-Regular`, `KaTeX_Size3-Regular`, `KaTeX_Size4-Regular`, `KaTeX_Typewriter-Regular`)
  - License: **SIL Open Font License, Version 1.1** (`crates/hobel-kit/assets/math/OFL.txt`)
  - Copyright (c) 2009–2010 Design Science, Inc.
  - Copyright (c) 2014–2018 Khan Academy (KaTeX)

---

## 2. Sandboxed LaTeX Display-Math Typesetter (`crates/hobel-kit/assets/math/ratex-math.wasm.deflate`, feature `hobel-kit/math`)

Built reproducibly from `tools/ratex-math-wasm/` (`scripts/build-math-wasm.sh`):

- **RaTeX** (`ratex-parser`, `ratex-layout`, `ratex-types`, `ratex-font`, `ratex-lexer` `0.1.16`, `https://github.com/erweixin/RaTeX`) — **MIT License**
- **unicode-normalization** (`0.1.26`, compiled inside `ratex-math.wasm`, `https://github.com/unicode-rs/unicode-normalization`) — **(MIT OR Apache-2.0) AND Unicode-3.0**
- **wasmi** (`wasmi`, `wasmi_core`, `wasmi_ir`, `wasmi_collections` `1.1.0`, native host interpreter, `https://github.com/wasmi-labs/wasmi`) — **MIT OR Apache-2.0**

---

## 3. Chromium Windows Cursor Bitmaps (`crates/hobel/src/input/cursor/*.png`)

18 PNG cursor images derived from Chromium's Windows cursor resources (`ui/resources/cursors/*.cur` in `https://chromium.googlesource.com/chromium/src`, declared in `ui/resources/ui_unscaled_resources.grd`). Each 32×32 1-bit `.cur` bitmap was converted to a 64×64 RGBA PNG by doubling each pixel (2× nearest-neighbor) while preserving its original hot spot in `crates/hobel/src/input/cursor.rs`:

- **`Cursor::Cell` (Windows)** — `cell.png` from `ui/resources/cursors/cell.cur`, hot spot `[7, 7]` (added in #582)
- **Middle-click autoscroll pan cursors (Windows and Linux, `crates/hobel/src/runtime/input/autoscroll.rs`)** — 11 files (`pan_east.png`, `pan_west.png`, `pan_north.png`, `pan_south.png`, `pan_north_east.png`, `pan_north_west.png`, `pan_south_east.png`, `pan_south_west.png`, `pan_middle.png`, `pan_middle_horizontal.png`, `pan_middle_vertical.png`) from `ui/resources/cursors/pan_*.cur`, hot spot `[16, 16]` (added in #874)
- **`Cursor::Grab`, `Cursor::Grabbing`, `Cursor::ZoomIn`, `Cursor::ZoomOut` (Windows)** — `grab.png` (`hand_grab.cur`, hot spot `[13, 13]`), `grabbing.png` (`hand_grabbing.cur`, hot spot `[13, 13]`), `zoom_in.png` (`zoom_in.cur`, hot spot `[6, 6]`), `zoom_out.png` (`zoom_out.cur`, hot spot `[6, 6]`) (added in #2123)
- **`Cursor::Alias`, `Cursor::Copy` (Windows)** — `alias.png` (`aliasb.cur`, hot spot `[7, 4]`), `copy.png` (`copy.cur`, hot spot `[7, 4]`) (added in #2379)

`ui/resources/cursors/` carries no separate license file; these resources are covered by Chromium's root `LICENSE` (**BSD 3-Clause License**):

```text
Copyright 2015 The Chromium Authors

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google LLC nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

---

## 4. Lucide Icons (`crates/hobel-icons/src/`)

376 curated SVG icon definitions in `crates/hobel-icons` are sourced from **Lucide Icons v1.88.0** (`https://github.com/lucide-icons/lucide`).

- **Lucide Icons** — **ISC License**

```text
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```

- **Feather Icons** (subset of Lucide icons derived from Feather, including `airplay`, `alert-circle`, `alert-triangle`, `arrow-down`, `arrow-left`, `arrow-right`, `arrow-up`, `arrow-up-right`, `calendar`, `cast`, `check`, `chevron-down`, `chevron-left`, `chevron-right`, `chevron-up`, `chevrons-left`, `chevrons-right`, `clipboard`, `clock`, `code`, `compass`, `corner-down-left`, `corner-up-left`, `database`, `download`, `external-link`, `hash`, `headphones`, `help-circle`, `info`, `italic`, `key`, `link`, `lock`, `log-in`, `log-out`, `minimize-2`, `minus`, `monitor`, `moon`, `more-horizontal`, `more-vertical`, `music`, `plus`, `radio`, `search`, `server`, `share`, `smartphone`, `square`, `tablet`, `terminal`, `trash-2`, `type`, `upload`, `x`, `x-circle`, `zoom-in`, `zoom-out`) — **MIT License**

```text
The MIT License (MIT)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```


## Fluent System Icons

Hobel Fluent includes Microsoft's Regular and Filled icon fonts and codepoint maps. Copyright © 2020 Microsoft Corporation. Distributed under the [MIT license](crates/hobel-fluent/assets/icons/LICENSE). [Pinned upstream source](crates/hobel-fluent/assets/icons/README.md).
