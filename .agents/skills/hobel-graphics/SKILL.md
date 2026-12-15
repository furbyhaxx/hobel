---
name: "hobel-graphics"
description: "Build custom GPU graphics, shaders, lighting, effects, vector canvases, and live video/camera surfaces in Hobel: Compositor<S> and El::effect slots, hobel-fx effect layers and procedural fills (glow, pulse, aurora, fire, electric, distort, liquid metal, mesh gradient, fluted glass), hobel-light 2D SDF lighting/soft shadows/GI/glass refraction, per-element custom WGSL El::shader, vector Shape/Path/SVG canvas, Pixels/NativeSurface/Player/CameraStream, and hobel-ref differential checks. Use on top of the hobel skill whenever authoring custom GPU passes, shaders, visual effects, vector drawing, or video/camera surfaces."
license: "MIT"
compatibility: "OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, GitHub Copilot"
metadata:
  version: "1.0.0"
  created: "2026-12-13T20:48:00+01:00"
  updated: "2026-12-13T20:48:00+01:00"
  verified: "2026-12-13"
  owner: "hobel"
  delete-when: "hobel-fx, hobel-light, Compositor, or media surface APIs materially change without refreshing this skill."
  keywords: "hobel,hobel-fx,hobel-light,wgpu,wgsl,shaders,compositor,sdf,lighting,glass,canvas,svg,vector,video,camera,native-surface"
---

# Hobel Graphics, Effects, Shaders, Canvas, and Media

General Hobel app structure, layout, and testing live in the `hobel` skill. Load this skill on top of `hobel` when attaching a `Compositor<S>`, adding `hobel-fx` or `hobel-light` passes, authoring custom WGSL `El::shader` effects, drawing vector canvases, or rendering live video/camera surfaces.

## Workflow

1. **Pick the lightest rendering primitive that achieves the visual:**
   - Standard UI shapes, squircles, gradients, analytic Gaussian outer/inset shadows, soft clips, and `backdrop_blur`: use built-in `El` modifiers (single 128-byte uber-quad pass, zero extra render passes).
   - Vector strokes, Béziers, compound paths with holes, SVG paths (`Path::from_svg`, `Shape::fill_svg`), waveforms, custom pixel-art or tiled patterns: use `canvas(draw)` (wrap static drawings in `hobel::memo`).
   - Animated special effects or procedural fills (`Glow`, `Pulse`, `Aurora`, `Fire`, `Electric`, `Distort`, `Shimmer`, `Sparkle`, `LiquidMetal`, `MeshGradient`, `FlutedGlass`, `Metaballs`, `Voronoi`, `Waves`, `Dither`, `Halftone`): attach a `Compositor<S>` using `hobel-fx`.
   - Real-time 2D SDF soft shadows, bevel normals, god rays, radiance-cascade GI, or thick refracting glass: attach a `Compositor<S>` using `hobel-light` (`LightRenderer` / `GlassRenderer`).
   - Custom compute or fragment pipelines: use `El::effect(mark, data)` + `Compositor<S>` (with `wgpu::PipelineCache` built off the UI thread, see `examples/gpu-compute`), or per-element `El::shader(ShaderSpec)`.
     `hobel-ref` paints custom shader layers magenta, respecting the composite clip and opacity. Inspect `Scene::shader_placeholders()` for the affected nodes; verify WGSL output with GPU pixel tests.
   - Video / live camera / dynamic pixel streams: use `Player`, `CameraStream`, `NativeSurface`, or `Pixels`.
2. **Preserve zero-idle-cost and deterministic phase invariants:**
   - Implement `Compositor::animating` honestly — return `false` when intensities are `0` or effects are settled so idle windows draw zero frames.
   - Drive animated speed changes through `hobel_motion::Phase` on the caller side rather than multiplying raw time by an animated speed in WGSL (prevents phase jumps).
   - Respect `cx.is_reduced_motion()` (hold settled static poses) and `cx.system_reduced_transparency()` (fall back cleanly from frosted/glass passes).
   - Cull off-viewport or zero-intensity layers in `prepare`.
3. **Verify across backends and headlessly:**
   - Capture exact virtual-clock frames with `--snap out.png --at <seconds>`, `--strip`, or `--video` (`examples/showreel`, `examples/shapes`, `examples/cursed-settings`, `examples/lab`).
   - Keep `srgb_blend` expectations consistent (`Offscreen::new` blends sRGB by default; `hobel-fx` outputs premultiplied linear light).

### Read on demand

| Task | Read |
| --- | --- |
| `Compositor`, `hobel-fx`, `hobel-light`, `Shape`/`canvas`, `Pixels`/`NativeSurface`/`Player`/`CameraStream` APIs & patterns | [references/fx-light-and-media.md](./references/fx-light-and-media.md) |
