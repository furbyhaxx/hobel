# Hobel FX, Lighting, Canvas, and Media Reference

Read this reference when wiring `Compositor<S>`, `hobel-fx`, `hobel-light`, `Shape`/`canvas`, or `NativeSurface`/`Player`/`CameraStream`.

## `Compositor<S>` and `El::effect`

- Attach a custom compositor with `App::compositor(..)` or `hobel::run_with` to encode custom `wgpu` passes while keeping Hobel's layout, springs, input, windows, and headless `--snap`/`--video` tooling intact.
- Place `El::effect(mark, data)` slots in the `El` tree; during frame encoding, Hobel hands the compositor each `EffectSite` rect, clip, and GPU handle (`Frame::gpu_handle`).
- Build heavy custom pipelines on a worker thread and persist a `wgpu::PipelineCache` so frame 1 stays fast (reference: `examples/gpu-compute`).

## `hobel-fx` (effects and procedural fills)

- Pure functional contract: every effect is a pure function of `(pixel, params, time, seed)` — deterministic on Hobel's virtual clock for `--snap` and `--video`.
- Layers with `intensity == 0.0` or off-viewport bounds are culled in `prepare` at zero GPU cost.
- **Effect parameter types (`crates/hobel-fx/src/lib.rs`):** `GlowParams` (`GlowStyle`), `PulseParams` (`PulseStyle`), `ElectricParams` (`ElectricStyle`), `FireParams` (`FireStyle`), `DistortParams` / `LensParams`, `MotionBlurParams` (`BlurMode`, `MotionSamples`, `Pose`), `ShimmerParams`, `SparkleParams`, `AuroraParams`, `GrainParams`.
- **Procedural fills (`FillStyle`, `FillParams`, `fill_styles()`):** `LiquidMetalParams`, `MeshGradientParams`, `DitherParams` (`DitherPattern`), `GrainGradientParams`, `FlutedGlassParams`, `MetaballParams`, `SwirlParams`, `VoronoiParams`, `WaveParams`, `HalftoneParams`, `PlasticParams`.
- Reference apps: `examples/cursed-settings`, `examples/lab`, `examples/showreel`.

## `hobel-light` (2D SDF lighting and refracting glass)

- Every Hobel rounded rect is an exact 2D SDF, so `hobel-light` builds a union occluder field (`Prim` with `FLAG_OCCLUDER`, `FLAG_EMISSIVE`, `FLAG_RAISED`, `FLAG_GI_HINT`, `FLAG_UNLIT`) and computes half-res soft shadows, bevel normals, GGX highlights, optional quarter-res 2D radiance-cascade GI, and full-res compositing (up to `MAX_LIGHTS = 8`).
- With zero lights and zero emitters, `LightRenderer::render` records nothing and returns `false`.
- `Glass` / `GlassRenderer` / `GlassSettings` render thick refracting glass slabs with dispersion, caustics, and frosted mip pyramids over lit UI frames.
- Reference apps: `examples/lab`, `examples/site-scenes`.

## Vector `canvas`, `Shape`, and `Pixels`

- Draw arbitrary vector geometry with `canvas(draw)` + `Shape` / `Path` (`Path::from_svg`, `Shape::fill_svg`, `stroke_svg`, `FillRule`, `LineCap`). Wrap unchanging vector art in `hobel::memo` so tessellation does not repeat on unrelated commits.
- Image controls: `El::image_filter(ImageFilter::Nearest)` for pixel art, `El::pixels_tint` for runtime-tinted symbolic icons, `El::pixels_wrap` / `El::pixels_tile` (`PixelsWrap`) for tiled patterns, `El::cutout_circles` for multi-hole circular cutouts, and `Pixels::replace` / `with_rgba` to update dynamic RGBA buffers without re-running `view`.
- Reference app: `examples/shapes`.

## Video, audio, and camera surfaces (`hobel-media`)

- **Video playback:** `Player::file(path)` + `.video(&player, SurfaceFit::Fit)` + `player.play()`; call `player.set_muted(false)` for audio; `Thumbnails::request(path).at(seconds).start()` extracts stills without playing.
- **Zero-copy native surfaces:** `NativeSurface` imports macOS `IOSurface` (`CVMetalTextureCache`), Windows D3D shared textures, and Linux dmabufs; Android currently uploads decoded frames via CPU-backed `ByteFrame` (`NativeSurface::push_bytes`).
- **Live camera:** `CameraStream` streams frames into a `NativeSurface`.
- Reference apps: `examples/video-player`, `examples/video-tiles`.
