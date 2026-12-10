---
document:
  type: "plan"
  id: "PLAN-0014"
  title: "Optional domain extensions: foreign-parent desktop/DAW hosting, audio controls, and sandboxed Blitz HTML/CSS island"
  description: "Scoped, opt-in extension crates for embedding Hobel inside foreign desktop/DAW parent windows with parameter-aware audio controls, and optionally embedding a sandboxed Blitz HTML/CSS document island."
  status: "draft"
  revision: 1
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-10T14:52:18+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Initial plan derived from RES-ui-framework-landscape-2026 (Vizia vizia_baseview/vizia-plug, Dioxus/Freya Blitz)"
      changes: ["Created PLAN-0014 covering optional foreign-parent desktop hosting, audio controls, and sandboxed Blitz HTML island"]
---

# Optional domain extensions: foreign-parent desktop/DAW hosting, audio controls, and sandboxed Blitz HTML/CSS island

## Outcome

Hobel stays lean by default while unlocking two high-leverage specialized markets via strictly opt-in crates (excluded from core default dependencies):
1. **Foreign-parent desktop & audio-plugin hosting (`hobel-embed` / `hobel-audio`):** attach a Hobel `Runtime` inside a foreign HWND / `NSView` / X11 parent window (VST3/CLAP DAWs, CAD/DCC panels, host apps) with stop-when-idle discipline, lock-free audio-thread parameter channels, and accessible rotary knob / XY-pad / meter controls.
2. **Sandboxed HTML/CSS document island (`hobel-html`):** render arbitrary static/controlled HTML+CSS (emails, generated docs, rich reports) inside a Hobel element via `blitz-dom` + `blitz-html` + `blitz-paint`, with local-only resource policy by default and explicit capability boundaries.

## Progress

- **Done** — Host-driven Apple/Android embedding (`crates/hobel/src/platform/embed.rs`, `embed_frame.rs`), `crates/hobel/src/render/element_shader.rs` & `compose.rs`, `hobel-kit` Markdown/Mermaid/Math.
- **Now** — Slice 1: foreign-parent desktop host contract (macOS `NSView`, Windows `HWND`, Linux X11) extending `platform/embed.rs`.
- **Next** — Slice 2: parameter-aware audio controls (`RotaryKnob`, `XYPad`, `PeakMeter`, `NormalizedMap`) and lock-free parameter bridge.
- **Later** — Slice 3: experimental sandboxed `hobel-html` Blitz island crate with explicit capability ledger and differential tests.

## Current behavior and entry points

| Area | Current files |
|---|---|
| Embedded hosts | `crates/hobel/src/platform/embed.rs`, `crates/hobel/src/platform/embed_frame.rs`, `crates/hobel/src/platform/embed_tests.rs` |
| Desktop platform shells | `crates/hobel/src/platform/{macos,win32,x11}/` |
| Controls | `crates/hobel-kit/src/controls/` (`slider.rs`, `number_field/`) |
| Rich documents | `crates/hobel-kit/src/markdown/`, `crates/hobel-mermaid/` |

Today `platform/embed.rs` supports Apple `CAMetalLayer`/AppKit and Android `HobelView`, but there is no cross-platform foreign-parent desktop host (`HasWindowHandle`) for Win32/macOS/X11 plugins, no audio rotary/meter widgets, and no HTML/CSS document renderer beyond Hobel's Markdown/HTML-clipboard subset.

## Slice 1 — Foreign-parent desktop host contract

**Goal:** generalize `platform/embed.rs` so a foreign desktop host (DAW, editor, native C++/Swift/C# app) can attach and drive a Hobel UI inside a supplied parent window handle without Hobel owning the process event loop.

- [ ] Define `ParentedHost<S>` accepting `raw_window_handle::RawWindowHandle` (Win32 `HWND`, macOS `NSView`, Linux X11 `Window`), scale factor, and host callbacks (`request_resize`, `request_frame`, `keyboard_focus_changed`).
- [ ] Handle attach/detach/reopen cleanly (DAWs repeatedly open and destroy editor windows while keeping DSP state alive), DPI scale changes, GPU device loss, and AccessKit attachment where supported.
- [ ] Enforce Hobel's **stop-when-idle invariant**: never spin a continuous 60/120 Hz redraw loop when idle (explicit improvement over Vizia's `baseview` continuous default).
- [ ] Document X11 vs Wayland realities explicitly (child X11 window is not generic Wayland embedding).

**Tests:**
- Headless lifecycle tests in `crates/hobel/src/platform/embed_tests.rs`: attach → resize → hide → detach → reopen → idle-zero-frames.
- Smoke-test harness embedding `ParentedHost` inside a minimal foreign parent window on Linux X11, macOS, and Windows.

**Done when:** a foreign parent window can host, resize, focus, close, and reopen a Hobel UI cleanly with 0 idle GPU submissions.

## Slice 2 — Parameter-aware audio controls and lock-free parameter bridge

**Goal:** provide first-class audio/instrument controls with proper DAW automation semantics and full accessibility.

- [ ] Add `NormalizedMap` (`Linear`, `Power`, `LogFrequency`, `Decibel`) with tested round-trips, snapping, and invalid-range guards (no silent NaN/Inf on log ≤ 0).
- [ ] Add accessible `RotaryKnob`, `XYPad`, and `PeakMeter` controls (vertical/circular drag, Shift fine-adjust, scroll wheel, keyboard arrows/Home/End, double-click reset to default, AccessKit slider role + formatted value text, modulation ring overlay).
- [ ] Design the host/audio-thread parameter bridge around **bounded, lock-free atomics / ring buffers** (explicitly avoiding `vizia-plug`'s mutex on audio-callable paths), with `begin_gesture` / `set_normalized` / `end_gesture` automation events.

**Tests:**
- Unit tests for `NormalizedMap` round-trips, boundary clamping, and step snapping.
- `TestApp` interaction + AccessKit tests for `RotaryKnob` drag, fine-drag, keyboard stepping, and default reset.

**Done when:** a sample CLAP/standalone synth panel runs at 120 Hz with lock-free parameter sync, accessible controls, and 0 idle GPU work when meters are silent.

## Slice 3 — Experimental sandboxed Blitz HTML/CSS island (`crates/hobel-html`) (sparse)

- Prototype an optional, non-default workspace crate `crates/hobel-html` integrating `blitz-dom` + `blitz-html` + `blitz-paint` (never `blitz-shell`) into a Hobel element.
- Enforce strict defaults:
  - **Local-only resource policy by default** (no network or arbitrary `file://` fetches unless app supplies an explicit allow-listed loader with byte/redirect caps).
  - Bounded image/font/layout caches in entries and bytes; 0 frames when idle.
  - Honest generated **capability ledger** (inspired by Zgui's `docs/parity.md`): explicitly document what is unsupported (no JS, no `<video>`/`<audio>`, partial forms/SVG) so nobody mistakes it for a web browser.
- Prove measurement under Hobel constraints, scroll/link/selection/a11y bridging, and predictable GPU texture compositing across `wgpu` and `metal-backend`.

## What not to do

- Never pull Blitz, Stylo, or audio-plugin dependencies into core `crates/hobel` default builds.
- Never take a mutex on an audio-thread-callable parameter path.
- Never market `hobel-html` as a full browser or WebView replacement.
