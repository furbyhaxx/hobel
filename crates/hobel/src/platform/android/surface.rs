//! Shared Android `ANativeWindow` swapchain and `Gpu` device reused across every page in the
//! activity's [`PageStack`](super::stack::PageStack), avoiding swapchain detach/reattach churn
//! when pages push or pop.

#![allow(unsafe_code)]

#[cfg(target_os = "android")]
use std::ffi::c_void;
#[cfg(target_os = "android")]
use std::sync::Arc;

#[cfg(target_os = "android")]
use crate::frame::capture::{CaptureClient, GpuCaptureBatch, encode_gpu_captures};
#[cfg(target_os = "android")]
use crate::compose::{Compositor, Frame};
#[cfg(target_os = "android")]
use crate::frame::clock::FrameClock;
#[cfg(target_os = "android")]
use crate::frame::host_step;
use crate::frame::host_step::Acquire;
#[cfg(target_os = "android")]
use crate::platform::embed::{android_gpu_and_surface, create_android_surface, EmbedFrame};
#[cfg(target_os = "android")]
use crate::platform::embed_frame::{self, EmbedSurface};
use crate::platform::embed_frame::{EmbedSurfaceEvent, EmbedSurfaceHealth};
#[cfg(target_os = "android")]
use crate::render::{Gpu, Renderer};
#[cfg(target_os = "android")]
use crate::runtime::{AppDriver, Runtime, RuntimeCore};
#[cfg(target_os = "android")]
use crate::time::Instant;
use crate::window::Missed;

#[cfg(target_os = "android")]
mod draw;

/// Single swapchain acquisition outcome translated from `wgpu::CurrentSurfaceTexture`.
pub(super) enum AcquireOutcome<T> {
    Ready(T),
    OutdatedOrLost,
    Other,
}

/// Guards swapchain acquisition against a lost GPU device and missing surface, retrying once
/// through `reconfigure` on `Outdated`/`Lost` only while the GPU remains healthy.
pub(super) fn acquire_guarded<T>(
    mut gpu_lost: impl FnMut() -> bool,
    has_surface: bool,
    mut get_texture: impl FnMut() -> AcquireOutcome<T>,
    mut reconfigure: impl FnMut() -> Result<(), String>,
) -> Acquire<T> {
    if gpu_lost() || !has_surface {
        return Acquire::Missed(Missed::Unconfigured);
    }
    let mut retries = 1u8;
    loop {
        match get_texture() {
            AcquireOutcome::Ready(frame) => return Acquire::Ready(frame),
            AcquireOutcome::OutdatedOrLost => {
                if gpu_lost() {
                    return Acquire::Missed(Missed::Unconfigured);
                }
                if let Err(error) = reconfigure() {
                    eprintln!("hobel: android surface refused reconfiguration: {error}");
                    return Acquire::Missed(Missed::Unconfigured);
                }
                if retries == 0 {
                    return Acquire::Missed(Missed::Outdated);
                }
                retries -= 1;
            }
            AcquireOutcome::Other => return Acquire::Missed(Missed::Timeout),
        }
    }
}

/// Configures a candidate surface size before committing it into `config`, so a rejected resize
/// preserves the last valid dimensions and does not reset `surface_health` from `GaveUp` back
/// to `Ready`.
pub(super) fn apply_resize_config(
    config: &mut wgpu::SurfaceConfiguration,
    surface_health: &mut EmbedSurfaceHealth,
    size: (u32, u32),
    configure: impl FnOnce(&wgpu::SurfaceConfiguration) -> Result<(), String>,
) -> Result<(), String> {
    if config.width == size.0 && config.height == size.1 {
        surface_health.step(EmbedSurfaceEvent::Resized);
        return Ok(());
    }
    let mut candidate = config.clone();
    candidate.width = size.0;
    candidate.height = size.1;
    configure(&candidate)?;
    *config = candidate;
    surface_health.step(EmbedSurfaceEvent::Resized);
    Ok(())
}

/// The swapchain composite alpha mode and resulting runtime transparency for an Android surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SurfaceAlpha {
    pub mode: wgpu::CompositeAlphaMode,
    pub transparent: bool,
}

/// Chooses the swapchain `CompositeAlphaMode` and effective `RuntimeCore::transparent` for an
/// Android `ANativeWindow` surface requesting `transparent`.
///
/// - Opaque pages (`transparent == false`) keep `default_mode` (`Auto`, matching prior behavior).
/// - Transparent Vulkan surfaces take the first translucent mode from `translucent`
///   (`PreMultiplied -> PostMultiplied -> Inherit`, matching `render::translucency::mode_of`),
///   falling back to opaque if the driver advertises none.
/// - Transparent GLES surfaces (`wgpu::Backend::Gl`) keep `default_mode` while enabling runtime
///   transparency because `wgpu-hal`'s GLES adapter advertises only `[Opaque]` even though EGL
///   configures an 8-bit alpha buffer (`ALPHA_SIZE = 8`) and SurfaceFlinger composites
///   premultiplied alpha when `SurfaceHolder` uses `PixelFormat.TRANSLUCENT`.
pub(super) fn select_surface_alpha(
    default_mode: wgpu::CompositeAlphaMode,
    translucent: Option<wgpu::CompositeAlphaMode>,
    backend: wgpu::Backend,
    transparent: bool,
) -> SurfaceAlpha {
    if !transparent {
        return SurfaceAlpha {
            mode: default_mode,
            transparent: false,
        };
    }
    if let Some(mode) = translucent {
        return SurfaceAlpha {
            mode,
            transparent: true,
        };
    }
    if backend == wgpu::Backend::Gl {
        return SurfaceAlpha {
            mode: default_mode,
            transparent: true,
        };
    }
    SurfaceAlpha {
        mode: default_mode,
        transparent: false,
    }
}

/// Configures a candidate `alpha_mode` before committing it into `config`, preserving the prior
/// alpha mode if the swapchain refuses reconfiguration.
pub(super) fn apply_alpha_config(
    config: &mut wgpu::SurfaceConfiguration,
    alpha: SurfaceAlpha,
    configure: impl FnOnce(&wgpu::SurfaceConfiguration) -> Result<(), String>,
) -> Result<(), String> {
    if config.alpha_mode == alpha.mode {
        return Ok(());
    }
    let mut candidate = config.clone();
    candidate.alpha_mode = alpha.mode;
    configure(&candidate)?;
    *config = candidate;
    Ok(())
}

/// Maps an Android `Choreographer.doFrame(frameTimeNanos)` timestamp (`CLOCK_MONOTONIC` ns)
/// onto a monotonic [`Instant`] anchored at `(now, now_nanos)` so `FrameClock` advances by the
/// display's true vsync cadence instead of UI-thread handler wake jitter.
///
/// - `frame_time_nanos <= 0` or `now_nanos <= 0` falls back to `now`.
/// - Stale timestamps older than `MAX_BACK_OFFSET_NS` (50 ms) or forward timestamps past
///   `MAX_LEAD_NS` (50 ms) are clamped so clock discontinuities never jump animation time.
/// - Result is always clamped monotonically to `>= last`.
pub(crate) fn choreographer_frame_target(
    frame_time_nanos: i64,
    now: crate::time::Instant,
    now_nanos: i64,
    last: Option<crate::time::Instant>,
) -> crate::time::Instant {
    const MAX_BACK_OFFSET_NS: i64 = 50_000_000;
    const MAX_LEAD_NS: i64 = 50_000_000;
    let candidate = if frame_time_nanos > 0 && now_nanos > 0 {
        let delta = frame_time_nanos
            .saturating_sub(now_nanos)
            .clamp(-MAX_BACK_OFFSET_NS, MAX_LEAD_NS);
        if delta >= 0 {
            now + std::time::Duration::from_nanos(delta as u64)
        } else {
            now.checked_sub(std::time::Duration::from_nanos((-delta) as u64))
                .unwrap_or(now)
        }
    } else {
        now
    };
    last.map_or(candidate, |prev| candidate.max(prev))
}

#[cfg(target_os = "android")]
#[allow(clippy::unnecessary_cast, reason = "32-bit Android has 32-bit `timespec` fields")]
fn monotonic_nanos() -> i64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid out-pointer to `libc::timespec`.
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) } == 0 {
        (ts.tv_sec as i64)
            .saturating_mul(1_000_000_000)
            .saturating_add(ts.tv_nsec as i64)
    } else {
        0
    }
}

/// Selective partial-damage area threshold on Android TBDR GPUs: keep retained partial redraws
/// only for small idle updates (blinking caret, single-field typing, small badge/token updates)
/// where `< 15%` of pixels changed; larger changes redraw directly in a single TBDR pass.
#[cfg(target_os = "android")]
const ANDROID_PARTIAL_DAMAGE_MAX_SHARE: f32 = 0.15;

#[cfg(target_os = "android")]
struct AttachedSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// Usages advertised by `surface.get_capabilities(adapter)` so `COPY_SRC` can be added lazily
    /// on the first frame that actually emits a backdrop blur or effect backdrop read, preserving
    /// lossless hardware framebuffer compression (UBWC / AFBC) on ordinary frames.
    supported_usages: wgpu::TextureUsages,
}

/// A configured surface, its alpha pass, whether it is transparent, its size in points and its
/// scale.
#[cfg(target_os = "android")]
type ConfiguredSurface = (AttachedSurface, Option<crate::render::surface_alpha::AlphaSurface>, bool, (f32, f32), f32);

#[cfg(target_os = "android")]
struct PreparedPageFrame {
    frame: wgpu::SurfaceTexture,
    target: wgpu::TextureView,
    encoder: wgpu::CommandEncoder,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    part: Option<Vec<[i32; 4]>>,
    present_rect: Option<Vec<[i32; 4]>>,
    capture: Option<GpuCaptureBatch>,
}

/// One shared Android `ANativeWindow` swapchain and `Gpu` device reused across every page in the
/// activity's page stack.
#[cfg(target_os = "android")]
pub(crate) struct AndroidSurface {
    gpu: Arc<Gpu>,
    surface: Option<AttachedSurface>,
    alpha: Option<crate::render::surface_alpha::AlphaSurface>,
    damage: crate::window::damage::Damage,
    present_worker: Option<crate::frame::present_worker::PresentWorker>,
    last_frame_target: Option<Instant>,
    surface_srgb_blend: bool,
    requested_transparent: bool,
    effective_transparent: bool,
    generation: u64,
    suspended: bool,
    surface_health: EmbedSurfaceHealth,
}

#[cfg(target_os = "android")]
impl AndroidSurface {
    /// Creates the shared GPU/surface wrapper from an `ANativeWindow *`.
    ///
    /// # Safety
    /// `native_window` must be a valid `ANativeWindow *` outliving the attached surface until
    /// [`Self::detach_surface`] or drop.
    pub(crate) unsafe fn from_native_window(
        native_window: *mut c_void,
        viewport: (f32, f32),
        scale: f32,
        srgb_blend: bool,
        transparent: bool,
        wide_color: bool,
    ) -> Result<(Self, (f32, f32), f32), String> {
        // SAFETY: caller upholds `from_native_window`'s safety contract.
        let (gpu, surface) = unsafe { android_gpu_and_surface(native_window, transparent) }?;
        let (attached, alpha, effective_transparent, size, scale) =
            Self::configure_surface(&gpu, surface, viewport, scale, srgb_blend, transparent, wide_color)?;
        let srgb_blend = srgb_blend && !crate::window::is_wide_color_config(&attached.config);
        let surface = Self {
            gpu,
            surface: Some(attached),
            alpha,
            damage: crate::window::damage::Damage::default(),
            present_worker: crate::frame::present_worker::PresentWorker::spawn(),
            last_frame_target: None,
            surface_srgb_blend: srgb_blend,
            requested_transparent: transparent,
            effective_transparent,
            generation: 1,
            suspended: viewport.0 <= 0.0 || viewport.1 <= 0.0,
            surface_health: EmbedSurfaceHealth::default(),
        };
        Ok((surface, size, scale))
    }

    fn wait_present(&mut self) {
        if let Some(worker) = &mut self.present_worker {
            worker.wait();
        }
    }

    fn configure_surface(
        gpu: &Gpu,
        surface: wgpu::Surface<'static>,
        viewport: (f32, f32),
        scale: f32,
        srgb_blend: bool,
        transparent: bool,
        wide_color: bool,
    ) -> Result<ConfiguredSurface, String> {
        let scale = scale.max(1.0);
        let max_dim = gpu.device.limits().max_texture_dimension_2d.max(1);
        let px_w = ((viewport.0.max(1.0) * scale).round() as u32).clamp(1, max_dim);
        let px_h = ((viewport.1.max(1.0) * scale).round() as u32).clamp(1, max_dim);
        let (mut config, translucent) =
            crate::window::surface_config_with(&surface, &gpu.adapter, (px_w, px_h), srgb_blend, true, wide_color, true)
                .ok_or_else(|| {
                "Android ANativeWindow has no supported wgpu surface configuration".to_owned()
            })?;
        let supported_usages = config.usage;
        // Omit `COPY_SRC` on initial Android swapchain configuration so Adreno UBWC and Mali AFBC
        // framebuffer compression remain active when no backdrop blur or readback is present.
        config.usage &= !wgpu::TextureUsages::COPY_SRC;
        let alpha = select_surface_alpha(
            config.alpha_mode,
            translucent,
            gpu.adapter.get_info().backend,
            transparent,
        );
        config.alpha_mode = alpha.mode;
        if transparent && !alpha.transparent {
            eprintln!("hobel: android surface transparency is unavailable on this GPU adapter; using an opaque surface");
        }
        if let Err(error) = crate::window::configure(&surface, gpu, &config) {
            if !crate::window::is_wide_color_config(&config) || gpu.is_lost() {
                return Err(error);
            }
            eprintln!("hobel: Android refused Display P3; falling back to sRGB: {error}");
            return Self::configure_surface(gpu, surface, viewport, scale, srgb_blend, transparent, false);
        }
        let target_format = crate::window::blend_target(config.format, srgb_blend);
        let alpha_surface =
            crate::window::alpha_pass(gpu, alpha.transparent, &config, target_format);
        let size = (px_w as f32 / scale, px_h as f32 / scale);
        Ok((
            AttachedSurface {
                surface,
                config,
                supported_usages,
            },
            alpha_surface,
            alpha.transparent,
            size,
            scale,
        ))
    }

    /// Reattaches a fresh `ANativeWindow *` after [`Self::detach_surface`].
    ///
    /// # Safety
    /// `native_window` must be a valid `ANativeWindow *` outliving the attached surface until
    /// the next [`Self::detach_surface`] or drop.
    pub(crate) unsafe fn attach_native_window(
        &mut self,
        native_window: *mut c_void,
        viewport: (f32, f32),
        scale: f32,
        srgb_blend: bool,
        transparent: bool,
        wide_color: bool,
    ) -> Result<((f32, f32), f32), String> {
        self.wait_present();
        self.damage.reset();
        self.surface = None;
        self.alpha = None;
        // SAFETY: caller upholds `attach_native_window`'s safety contract.
        let surface = unsafe { create_android_surface(&self.gpu.instance, native_window) }?;
        let (attached, alpha, effective_transparent, size, scale) =
            Self::configure_surface(&self.gpu, surface, viewport, scale, srgb_blend, transparent, wide_color)?;
        let srgb_blend = srgb_blend && !crate::window::is_wide_color_config(&attached.config);
        self.surface = Some(attached);
        self.alpha = alpha;
        self.surface_srgb_blend = srgb_blend;
        self.requested_transparent = transparent;
        self.effective_transparent = effective_transparent;
        self.generation = self.generation.wrapping_add(1).max(1);
        self.surface_health.step(EmbedSurfaceEvent::Resized);
        self.suspended = viewport.0 <= 0.0 || viewport.1 <= 0.0;
        Ok((size, scale))
    }

    pub(crate) fn wide_color(&self) -> bool {
        self.surface.as_ref().is_some_and(|attached| crate::window::is_wide_color_config(&attached.config))
    }

    /// Syncs the attached surface's `alpha_mode` when switching between opaque and transparent
    /// pages on the shared swapchain, returning the effective runtime transparency.
    pub(crate) fn sync_transparent(&mut self, want_transparent: bool, srgb_blend: bool) -> bool {
        if self.requested_transparent == want_transparent {
            return self.effective_transparent;
        }
        self.wait_present();
        self.damage.reset();
        let Some(attached) = &mut self.surface else {
            self.requested_transparent = want_transparent;
            self.effective_transparent = want_transparent;
            return self.effective_transparent;
        };
        let Some((next, translucent)) = crate::window::surface_config(
            &attached.surface,
            &self.gpu.adapter,
            (attached.config.width, attached.config.height),
            srgb_blend,
            true,
        ) else {
            return self.effective_transparent;
        };
        let alpha = select_surface_alpha(
            next.alpha_mode,
            translucent,
            self.gpu.adapter.get_info().backend,
            want_transparent,
        );
        if want_transparent && !alpha.transparent {
            eprintln!("hobel: android surface transparency is unavailable on this GPU adapter; using an opaque surface");
        }
        if let Err(error) = apply_alpha_config(&mut attached.config, alpha, |candidate| {
            crate::window::configure(&attached.surface, &self.gpu, candidate)
        }) {
            eprintln!("hobel: android surface refused alpha-mode reconfiguration: {error}");
            return self.effective_transparent;
        }
        self.requested_transparent = want_transparent;
        self.effective_transparent = alpha.transparent;
        let target_format = crate::window::blend_target(attached.config.format, srgb_blend);
        self.alpha = crate::window::alpha_pass(
            &self.gpu,
            alpha.transparent,
            &attached.config,
            target_format,
        );
        self.effective_transparent
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(super) fn device(&self) -> &wgpu::Device {
        &self.gpu.device
    }

    /// Re-syncs an existing per-page [`Renderer`] after swapchain reattachment.
    pub(crate) fn sync_renderer(&self, renderer: &mut Renderer, rt: &mut RuntimeCore) {
        if let Some(attached) = &self.surface {
            let target_format =
                crate::window::blend_target(attached.config.format, rt.srgb_blend());
            crate::window::rebuild_renderer_core(&self.gpu.device, renderer, target_format, rt);
        }
    }

    pub(crate) fn detach_surface(&mut self) {
        self.wait_present();
        self.damage.reset();
        self.surface = None;
        self.alpha = None;
        self.suspended = true;
    }

    pub(crate) fn resize(&mut self, viewport: (f32, f32), scale: f32) -> Option<((f32, f32), f32)> {
        if viewport.0 <= 0.0 || viewport.1 <= 0.0 {
            self.wait_present();
            self.damage.reset();
            self.suspended = true;
            return None;
        }
        self.wait_present();
        self.damage.reset();
        let scale = scale.max(1.0);
        let max_dim = self.gpu.device.limits().max_texture_dimension_2d.max(1);
        let px_w = ((viewport.0 * scale).round() as u32).clamp(1, max_dim);
        let px_h = ((viewport.1 * scale).round() as u32).clamp(1, max_dim);
        let (applied_w, applied_h) = if let Some(attached) = &mut self.surface {
            self.suspended = false;
            if let Err(error) = apply_resize_config(
                &mut attached.config,
                &mut self.surface_health,
                (px_w, px_h),
                |candidate| crate::window::configure(&attached.surface, &self.gpu, candidate),
            ) {
                eprintln!("hobel: android surface refused its new size: {error}");
            }
            if let Some(alpha) = &mut self.alpha {
                alpha.resize(
                    &self.gpu.device,
                    (attached.config.width, attached.config.height),
                );
            }
            (attached.config.width, attached.config.height)
        } else {
            (px_w, px_h)
        };
        Some(((applied_w as f32 / scale, applied_h as f32 / scale), scale))
    }

    /// Creates a per-page [`Renderer`] sharing this surface's [`Gpu`] device.
    pub(crate) fn new_renderer(&self, rt: &mut RuntimeCore) -> Result<Renderer, String> {
        let target_format = self
            .surface
            .as_ref()
            .map_or(wgpu::TextureFormat::Rgba8Unorm, |a| {
                crate::window::blend_target(a.config.format, rt.srgb_blend())
            });
        // Start with the Classic uber shader on Android (just like macOS) until text explicitly
        // requests GPU outlines: mobile tile GPUs (Adreno 6xx) suffer severe register spilling on
        // the Windfoil outline-integration shader even for atlas-cached glyphs.
        let mut renderer = Renderer::try_new_classic(&self.gpu.device, target_format)?;
        renderer.attach_gpu(&self.gpu);
        crate::window::rebuild_renderer_core(&self.gpu.device, &mut renderer, target_format, rt);
        Ok(renderer)
    }


    fn acquire(&mut self) -> Acquire<wgpu::SurfaceTexture> {
        self.wait_present();
        if self.gpu.is_lost() {
            return Acquire::Missed(Missed::Unconfigured);
        }
        let Some(attached) = &self.surface else {
            return Acquire::Missed(Missed::Unconfigured);
        };
        if attached.config.width == 0 || attached.config.height == 0 {
            return Acquire::Missed(Missed::Occluded);
        }
        let gpu = &self.gpu;
        acquire_guarded(
            || gpu.is_lost(),
            true,
            || match attached.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(f)
                | wgpu::CurrentSurfaceTexture::Suboptimal(f) => AcquireOutcome::Ready(f),
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    AcquireOutcome::OutdatedOrLost
                }
                _ => AcquireOutcome::Other,
            },
            || crate::window::configure(&attached.surface, gpu, &attached.config),
        )
    }

    fn needs_copy_src(&self, rt: &RuntimeCore) -> bool {
        self.surface.as_ref().is_some_and(|attached| {
            !attached.config.usage.contains(wgpu::TextureUsages::COPY_SRC)
                && attached.supported_usages.contains(wgpu::TextureUsages::COPY_SRC)
                && needs_drawable_readback(rt)
        })
    }

    // Keep UBWC/AFBC until a capture or backdrop actually needs drawable readback.
    fn ensure_copy_src_if_needed(&mut self, rt: &RuntimeCore) -> bool {
        if !self.needs_copy_src(rt) {
            return true;
        }
        self.wait_present();
        let Some(attached) = &mut self.surface else { return true };
        attached.config.usage |= wgpu::TextureUsages::COPY_SRC;
        self.damage.reset();
        if crate::window::configure(&attached.surface, &self.gpu, &attached.config).is_ok() {
            true
        } else {
            attached.config.usage.remove(wgpu::TextureUsages::COPY_SRC);
            false
        }
    }

    fn reblend(&mut self, renderer: &mut Renderer, rt: &mut RuntimeCore) -> bool {
        self.wait_present();
        self.damage.reset();
        let Some(attached) = &mut self.surface else {
            return false;
        };
        let ok = crate::window::reblend_core(
            &attached.surface,
            &self.gpu,
            &mut attached.config,
            renderer,
            &mut self.alpha,
            rt,
        );
        if ok {
            self.surface_srgb_blend = rt.srgb_blend();
        }
        ok
    }

    fn prepare_draw(
        &mut self,
        renderer: &mut Renderer,
        rt: &mut RuntimeCore,
        has_compositor: bool,
        frame: wgpu::SurfaceTexture,
    ) -> PreparedPageFrame {
        let attached = self
            .surface
            .as_ref()
            .expect("surface attached when drawable was acquired");
        let target_format = crate::window::blend_target(attached.config.format, rt.srgb_blend());
        let target = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: (target_format != attached.config.format).then_some(target_format),
            ..Default::default()
        });
        let size = (attached.config.width, attached.config.height);
        let config_format = attached.config.format;
        let copy_dst = attached.config.usage.contains(wgpu::TextureUsages::COPY_DST);
        let swap = crate::window::surface_configure_generation(&attached.surface);
        let images_changed = rt.images.pages.iter().any(|p| p.dirty.is_some());
        host_step::prepare_gpu_resources(renderer, &self.gpu, rt, size, true);
        let encoder = host_step::create_frame_encoder(&self.gpu);
        // Selective partial damage on Android: redraw only dirty rects when `< 15%` of the screen
        // changed (caret blink, single-field typing, badge/token updates) and the swapchain
        // supports `COPY_DST`. Larger updates (scrolls, transitions) render directly in one TBDR
        // pass without an intermediate copy.
        let in_place = self.alpha.is_none() && !images_changed && !has_compositor && copy_dst;
        let atlas = crate::window::damage::GlyphAtlas::of(&rt.text.atlas);
        let part = match self.damage.plan_with_threshold(
            &rt.instances,
            size,
            rt.clear_color(),
            swap,
            atlas,
            in_place,
            ANDROID_PARTIAL_DAMAGE_MAX_SHARE,
        ) {
            crate::window::damage::Plan::All(_) => None,
            crate::window::damage::Plan::Part { draw, present } => {
                renderer.arm_damage(
                    &self.gpu.device,
                    &self.gpu.queue,
                    &draw,
                    rt.clear_color(),
                    size,
                    config_format,
                    copy_dst,
                );
                Some(present)
            }
        };
        PreparedPageFrame {
            frame,
            target,
            encoder,
            size,
            format: target_format,
            part,
            present_rect: None,
            capture: None,
        }
    }

    fn submit_and_present(
        &mut self,
        renderer: &mut Renderer,
        mut prepared: PreparedPageFrame,
        captures: &CaptureClient,
    ) -> Instant {
        if let (Some(rects), Some(attached)) = (&prepared.present_rect, self.surface.as_ref()) {
            crate::window::damage::vulkan_present::set_present_rects(&attached.surface, rects);
        }
        let plain = renderer.submits_plainly() && !self.gpu.is_lost();
        if plain && prepared.capture.is_none() && let Some(worker) = &mut self.present_worker {
            renderer.before_submit(&mut prepared.encoder);
            renderer.note_plain_submit();
            let queue = self.gpu.queue.clone();
            let encoder = prepared.encoder;
            let frame = prepared.frame;
            worker.run(move || {
                queue.submit([encoder.finish()]);
                queue.present(frame);
                crate::render::gpu_events::presented();
            });
            if !self.gpu.is_lost() {
                renderer.warm_effects(&self.gpu.device);
            }
            return crate::time::now();
        }
        renderer.submit(&self.gpu.queue, prepared.encoder);
        if let Some(batch) = prepared.capture.take() {
            if self.gpu.is_lost() {
                batch.fail(crate::CaptureError::DeviceLost, &mut |id, result| captures.send(id, result));
            } else {
                batch.spawn_native(Arc::clone(&self.gpu), captures.sink());
            }
        }
        self.gpu.queue.present(prepared.frame);
        crate::render::gpu_events::presented();
        if !self.gpu.is_lost() {
            renderer.warm_effects(&self.gpu.device);
        }
        crate::time::now()
    }
}

#[cfg(target_os = "android")]
impl Drop for AndroidSurface {
    fn drop(&mut self) {
        self.wait_present();
    }
}

#[cfg(target_os = "android")]
fn needs_drawable_readback(rt: &RuntimeCore) -> bool {
    #[cfg(any(debug_assertions, feature = "tooling"))]
    if rt.inspector_burst_recording() {
        return true;
    }
    rt.has_pending_frame_captures() || rt.instances.iter().any(|i| {
        matches!(i.kind(), Some(crate::render::Kind::BackdropBlur))
            || (i.kind() == Some(crate::render::Kind::Effect) && i.params[0] != 0.0)
    })
}

#[cfg(test)]
#[path = "surface_tests.rs"]
mod tests;
