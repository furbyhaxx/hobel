# Islands: palette, geometry, and icon audit

These are the Slice 1 tokens and layout budgets for the Islands skins. The contrast audit measures the specified sRGB colors, not screenshots; rendered layout and platform checks belong to the skin's runtime and scene tests.

## Color tokens

| Token | JetBrainsDark | DeepNavy | CoolSlate | Use |
|---|---|---|---|---|
| `surface.frame` | `#26282b` | `#0f141e` | `#161a20` | Window ground and optional flush sidebar |
| `surface.island` | `#191a1c` | `#161d2b` | `#1f252e` | Independent working pane |
| `surface.layer_1` | `#2b2d30` | `#1d2638` | `#272f3b` | Popup, menu, and dock surface |
| `surface.layer_2` | `#393b40` | `#29354a` | `#343e4d` | Raised or hovered neutral control |
| `surface.selection` | `#2e436e` | `#1f3b6e` | `#274472` | Selected row or tab; also show a mark or underline |
| `accent.brand` | `#3574f0` | `#3b82f6` | `#3d7ef0` | Decorative accent, never the sole state cue |
| `accent.button` | `#3369d6` | `#2c62c4` | `#3064c6` | Filled action surface; use its own text and outline |
| `text.primary` | `#dfe1e5` | `#e3ebfb` | `#e4e9f2` | Main text on neutral and selection surfaces |
| `text.secondary` | `#bcbec4` | `#b6c5df` | `#bdc8d9` | Supporting text on neutral and selection surfaces |
| `text.muted` | `#9296a0` | `#95a8c6` | `#9ba8ba` | Quiet text on frame, island, and layer 1; on layer 2 or selection use secondary instead |
| `text.on_button` | `#ffffff` | `#ffffff` | `#ffffff` | All text and glyphs on the filled action |
| `border.decorative` | `#393b40` | `#29354a` | `#343e4d` | Decorative divider only |
| `border.control` | `#72767d` | `#7589a7` | `#7a899e` | Unfilled control boundary if both sides are frame, island, or layer 1 |
| `border.strong` | `#9ba5b5` | `#93a9ca` | `#9caec6` | Control boundary or selected indicator on layer 2 and selection; also works on lower layers |
| `border.filled` | `#ffffff` | `#ffffff` | `#ffffff` | Filled action boundary: same ink as `text.on_button` |
| `border.focus` | `#b6cfff` | `#a6c8ff` | `#a9c7ff` | Separate, offset keyboard focus ring; do not replace it with hover paint |
| `status.success` | `#85d996` | `#77d7a7` | `#81d6a2` | Positive status glyph and label |
| `status.warning` | `#f3c575` | `#f3c575` | `#f3ca83` | Warning glyph and label |
| `status.danger` | `#ff9e9e` | `#ffa3ae` | `#ffa3ae` | Error or destructive status glyph and label |
| `status.info` | `#9fc4ff` | `#9dc5ff` | `#9fc4ff` | Informational glyph and label |

The neutral surface steps establish depth without outlining every region. Status glyphs and labels stay on neutral or selection surfaces, not inside the filled action. Disabled controls keep their shape and accessible disabled state. Do not treat fill differences, a decorative divider, or the brand blue as sufficient evidence of a required visual boundary.

## WCAG 2.2 contrast measurements

Use [WCAG 2.2 relative luminance and contrast ratio](https://www.w3.org/TR/WCAG22/#contrast-minimum). Normalize each sRGB channel `s = channel / 255`; convert it to linear light using `s / 12.92` at `s <= 0.04045` or `((s + 0.055) / 1.055)^2.4` otherwise. Use `L = 0.2126 R + 0.7152 G + 0.0722 B` and divide `(lighter L + 0.05)` by `(darker L + 0.05)`. All values are calculated from the opaque hex tokens; the ratios are shown to four decimals and thresholds are applied before rounding. Normal text requires `≥4.5:1`; [non-text contrast](https://www.w3.org/TR/WCAG22/#non-text-contrast) requires `≥3:1` for meaningful outlines, focus and status indicators.

Surface order in the measurements: `F` frame, `I` island, `L1` layer 1, `L2` layer 2, `S` selection, `B` filled action.

| Palette | F luminance | I | L1 | L2 | S | B |
|---|---:|---:|---:|---:|---:|---:|
| JetBrainsDark | 0.0210407 | 0.0102930 | 0.0260376 | 0.0436795 | 0.0572094 | 0.1566200 |
| DeepNavy | 0.0069561 | 0.0122372 | 0.0193296 | 0.0351204 | 0.0454502 | 0.1325636 |
| CoolSlate | 0.0101365 | 0.0181170 | 0.0278013 | 0.0471114 | 0.0578048 | 0.1381994 |

| Palette | F / I | I / L1 | L1 / L2 | L2 / S |
|---|---:|---:|---:|---:|
| JetBrainsDark | 1.1783 | 1.2611 | 1.2320 | 1.1444 |
| DeepNavy | 1.0927 | 1.1140 | 1.2278 | 1.1214 |
| CoolSlate | 1.1327 | 1.1422 | 1.2482 | 1.1101 |

The following cells show ratios even for rejected combinations, which are in parentheses. `text.on_button` and `border.filled` share a row: the filled boundary must contrast against both its blue interior and the adjacent neutral surface. `border.focus` passes against all six surfaces. `border.strong` is separate from focus and is used for ordinary controls on raised/selected surfaces, and for the mark that distinguishes selection from the surface fill alone.

### JetBrainsDark

| Foreground | F | I | L1 | L2 | S | B |
|---|---:|---:|---:|---:|---:|---:|
| `text.primary` | 11.2887 | 13.3010 | 10.5468 | 8.5606 | 7.4803 | (3.8813) |
| `text.secondary` | 7.9537 | 9.3715 | 7.4310 | 6.0316 | 5.2704 | (2.7347) |
| `text.muted` | 4.9918 | 5.8816 | 4.6637 | (3.7854) | (3.3077) | (1.7163) |
| `border.control` | 3.2397 | 3.8172 | 3.0268 | (2.4568) | (2.1467) | (1.1139) |
| `border.strong` | 5.9424 | 7.0016 | 5.5519 | 4.5063 | 3.9376 | (2.0431) |
| `border.focus` | 9.4018 | 11.0777 | 8.7839 | 7.1297 | 6.2299 | 3.2325 |
| `text.on_button` / `border.filled` | 14.7803 | 17.4149 | 13.8090 | 11.2084 | 9.7939 | 5.0818 |
| `status.success` | 8.7012 | 10.2523 | 8.1294 | 6.5985 | 5.7657 | (2.9917) |
| `status.warning` | 9.1879 | 10.8257 | 8.5841 | 6.9675 | 6.0882 | (3.1590) |
| `status.danger` | 7.4862 | 8.8206 | 6.9942 | 5.6771 | 4.9606 | (2.5739) |
| `status.info` | 8.3151 | 9.7973 | 7.7686 | 6.3056 | 5.5099 | (2.8589) |

### DeepNavy

| Foreground | F | I | L1 | L2 | S | B |
|---|---:|---:|---:|---:|---:|---:|
| `text.primary` | 15.4000 | 14.0933 | 12.6515 | 10.3045 | 9.1894 | (4.8045) |
| `text.secondary` | 10.5705 | 9.6735 | 8.6839 | 7.0730 | 6.3075 | (3.2978) |
| `text.muted` | 7.6326 | 6.9849 | 6.2703 | (5.1071) | (4.5544) | (2.3812) |
| `border.control` | 5.1730 | 4.7340 | 4.2497 | (3.4614) | (3.0868) | (1.6139) |
| `border.strong` | 7.6977 | 7.0445 | 6.3239 | 5.1507 | 4.5933 | (2.4015) |
| `border.focus` | 10.8216 | 9.9033 | 8.8902 | 7.2410 | 6.4573 | 3.3761 |
| `text.on_button` / `border.filled` | 18.4353 | 16.8709 | 15.1450 | 12.3355 | 11.0005 | 5.7514 |
| `status.success` | 10.5894 | 9.6908 | 8.6994 | 7.0856 | 6.3188 | (3.3037) |
| `status.warning` | 11.4600 | 10.4875 | 9.4147 | 7.6681 | 6.8383 | (3.5753) |
| `status.danger` | 9.7462 | 8.9192 | 8.0067 | 6.5214 | 5.8156 | (3.0406) |
| `status.info` | 10.4151 | 9.5314 | 8.5563 | 6.9690 | 6.2148 | (3.2493) |

### CoolSlate

| Foreground | F | I | L1 | L2 | S | B |
|---|---:|---:|---:|---:|---:|---:|
| `text.primary` | 14.3312 | 12.6521 | 11.0773 | 8.8746 | 7.9943 | (4.5793) |
| `text.secondary` | 10.3327 | 9.1221 | 7.9866 | 6.3985 | 5.7639 | (3.3017) |
| `text.muted` | 7.2367 | 6.3889 | 5.5936 | (4.4814) | (4.0368) | (2.3124) |
| `border.control` | 4.9051 | 4.3304 | 3.7914 | (3.0375) | (2.7362) | (1.5674) |
| `border.strong` | 7.7187 | 6.8143 | 5.9661 | 4.7798 | 4.3057 | (2.4664) |
| `border.focus` | 10.2270 | 9.0289 | 7.9050 | 6.3331 | 5.7049 | 3.2679 |
| `text.on_button` / `border.filled` | 17.4603 | 15.4147 | 13.4959 | 10.8123 | 9.7398 | 5.5792 |
| `status.success` | 10.0387 | 8.8625 | 7.7594 | 6.2165 | 5.5998 | (3.2077) |
| `status.warning` | 11.2967 | 9.9732 | 8.7318 | 6.9955 | 6.3016 | (3.6097) |
| `status.danger` | 9.2307 | 8.1493 | 7.1349 | 5.7162 | 5.1492 | (2.9496) |
| `status.info` | 9.8228 | 8.6720 | 7.5925 | 6.0828 | 5.4794 | (3.1387) |

## Forced colors

When `Cx::system_contrast()` supplies a `SystemContrast`, use it for the whole window and its overlays, including every `IslandsScope` subtree. Do not blend with a custom palette. The values below are OS colors, not fixed hex values; their actual ratios depend on the user's system theme.

| Role | `SystemContrast` mapping |
|---|---|
| `surface.frame`, `surface.island`, `surface.layer_1`, `surface.layer_2` | `window` (`Canvas`) |
| `surface.selection` and selected marks | `highlight` (`Highlight`) for the fill, `highlight_text` for a mark inside the fill |
| `text.primary`, `text.secondary`, `text.muted` | `text` (`CanvasText`) on `window`; `highlight_text` on selection |
| `accent.brand` | No decorative accent; `link` (`LinkText`) for actual hyperlinks on `window` |
| `accent.button` / `text.on_button` | `button` / `button_text`; use `highlight` / `highlight_text` for active selected buttons |
| `border.decorative` | Omit when decorative. A boundary that must remain visible uses `text` on `window` instead |
| `border.control`, `border.strong`, `border.filled` | `text` on `window`, `button_text` on `button`, `highlight_text` inside selection |
| `border.focus` | Inset or offset with ink opposing its background: `text` on `window`, `button_text` on `button`, `highlight_text` on selection |
| `status.*` | On-surface text color; keep distinct icons and visible labels |
| Disabled control text | `disabled` (`GrayText`); preserve accessible disabled state |

No shadows, translucency, or motion in forced colors. Reduced-motion preference independently removes animated transitions. Keep visible geometry, focus, and status distinctions without those effects.

## Geometry budgets

Dimensions are visual targets in points at normal text scale, with `±2 pt` tolerance. Caps and touch target minima are hard limits, not subject to tolerance. Safe-area insets are additive to the tool dock, not part of its 56 pt controls. Preserve content at increased text scale by wrapping and scrolling, not clipping.

| Surface | Element | Budget |
|---|---|---|
| Desktop | Main toolbar | 44 pt high, excluding OS chrome insets |
| Desktop | Tool stripe | 48 pt icon-only; 80 pt with labels |
| Desktop | Tool tile | 40 pt square in icon-only mode |
| Desktop | Tool icon | 20 pt square |
| Desktop | Island header | 40 pt high |
| Desktop | Editor or step tab | 32 pt, 28 pt compact |
| Desktop | List row | 32 pt, 24 pt compact |
| Desktop | Frame gap between islands | 8 pt |
| Desktop | Island radius | 10 pt |
| Desktop | Row and button radius | 4 pt |
| Desktop | Tile radius | 6 pt |
| Desktop | Popup radius | 8 pt |
| Desktop | Status bar | 24 pt high |
| Desktop | Permission and questionnaire dock | ≤55% of host pane height |
| Mobile | App bar | 52 pt high |
| Mobile | Navigation drawer | `100vw − 20 pt`; leave the 20 pt scrim edge |
| Mobile | Tool dock | 56 pt high + bottom safe area |
| Mobile | Interactive hit target | ≥44 × 44 pt, with 48 × 48 dp for Android touch |
| Mobile | Bottom sheet radius | 14 pt |
| Mobile | Permission and questionnaire dock | ≤70% of viewport height |

The dock's header, step tabs, and action footer stay pinned. The remaining body scrolls continuously: a 900 pt option, preview, and note in a 320 pt viewport must allow offsets from 0 to 580 pt. Keyboard focus follows tabs → active question content and its controls → actions; no sticky header or footer may cover the focused control.

## Icon rights and attribution

**Decision:** use upstream IntelliJ Platform / ExpUI UI SVGs only after verifying a license header in each exact SVG, including light and dark variants. Use `hobel-icons` Lucide glyphs where no vetted JetBrains glyph fits. Do not source assets from IDE binaries or assume that the license covers product marks, third-party SVGs, or files with missing or different headers. The [JetBrains icon catalog](https://intellij-icons.jetbrains.design/) explicitly says *most*, not all, are Apache-licensed and asks readers to check each SVG. The repository's [`LICENSE.txt`](https://github.com/JetBrains/intellij-community/blob/b84dda8c363aeb8128176bf047860a6e29bdd5c1/LICENSE.txt) describes the IDE build terms; it is not the Apache license text.

At commit [`b84dda8c363aeb8128176bf047860a6e29bdd5c1`](https://github.com/JetBrains/intellij-community/tree/b84dda8c363aeb8128176bf047860a6e29bdd5c1/platform/icons/src/expui/actions), `checked.svg`, `checked_dark.svg`, `attach.svg`, and `attach_dark.svg` all carry this header:

```text
Copyright 2000-2024 JetBrains s.r.o. and contributors. Use of this source code is governed by the Apache 2.0 license.
```

For the first imported assets, add the exact source revision and paths to `THIRD_PARTY_NOTICES.md`, retain the per-file headers, and ship the full [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0.txt) text with source and binary distributions. [Section 4](https://www.apache.org/licenses/LICENSE-2.0#redistribution) also requires prominent modification notices on changed files and retaining applicable copyright, patent, trademark, and attribution notices. Record any asset changes where the source assets are stored; a generated catalog does not replace the notices. Include the applicable [upstream `NOTICE.txt`](https://github.com/JetBrains/intellij-community/blob/b84dda8c363aeb8128176bf047860a6e29bdd5c1/NOTICE.txt) attribution verbatim in the distributed third-party notices:

```text
This software includes code from IntelliJ IDEA
Copyright (C) JetBrains s.r.o.
https://www.jetbrains.com/idea/
```

Apache-2.0 assets can be distributed alongside Lucide under their original terms. For Lucide, retain the existing ISC copyright and permission notice in `THIRD_PARTY_NOTICES.md`; for Feather-derived Lucide glyphs keep the existing Feather MIT copyright and permission notice with copies or substantial portions. Do not replace either with the JetBrains notice. Like `hobel-fluent`'s Microsoft Fluent catalog, keep the source and license alongside bundled assets and generate the sorted lookup at build time. No SVGs are redistributed by this audit.
