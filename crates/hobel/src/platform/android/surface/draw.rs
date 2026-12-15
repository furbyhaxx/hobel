//! Per-page drawing and capture on the activity swapchain.

use super::*;

impl AndroidSurface {
    /// Draws one stacked Android page onto this shared swapchain, stepping animations to the
    /// Choreographer `frame_time_nanos` vsync timestamp when supplied.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_page<S: 'static>(
        &mut self,
        renderer: &mut Renderer,
        clock: &mut FrameClock,
        compositor: &mut Option<Box<dyn Compositor<S>>>,
        frame_reports: &mut crate::frame::encoded::FrameReports,
        captures: &CaptureClient,
        rt: &mut Runtime<S>,
        frame_time_nanos: i64,
    ) -> EmbedFrame {
        let target = if frame_time_nanos > 0 {
            let now = crate::time::now();
            let t = choreographer_frame_target(
                frame_time_nanos,
                now,
                monotonic_nanos(),
                self.last_frame_target,
            );
            self.last_frame_target = Some(t);
            Some(t)
        } else {
            None
        };
        let mut draw = PageDraw {
            surface: self,
            renderer,
            clock,
            compositor,
            frame_reports,
            captures,
            rt,
        };
        embed_frame::run_embed_frame_at(&mut draw, target).into()
    }
}

struct PageDraw<'a, S: 'static> {
    surface: &'a mut AndroidSurface,
    renderer: &'a mut Renderer,
    clock: &'a mut FrameClock,
    compositor: &'a mut Option<Box<dyn Compositor<S>>>,
    frame_reports: &'a mut crate::frame::encoded::FrameReports,
    rt: &'a mut Runtime<S>,
    captures: &'a CaptureClient,
}

impl<S: 'static> EmbedSurface for PageDraw<'_, S> {
    type Drawable = wgpu::SurfaceTexture;
    type Prepared = PreparedPageFrame;

    fn suspended(&self) -> bool {
        self.surface.suspended || self.surface.surface.is_none()
    }
    fn surface_health_mut(&mut self) -> &mut EmbedSurfaceHealth {
        &mut self.surface.surface_health
    }
    fn renderer_srgb_blend(&self) -> bool {
        let want = self.rt.core().srgb_blend();
        let needs_copy_src = self.surface.needs_copy_src(self.rt.core());
        if !needs_copy_src
            && self.renderer.srgb_blend() == want
            && self.surface.surface_srgb_blend == want
        {
            want
        } else {
            !want
        }
    }
    fn rt_srgb_blend(&self) -> bool {
        self.rt.core().srgb_blend()
    }
    fn reblend(&mut self) -> bool {
        if !self.surface.ensure_copy_src_if_needed(self.rt.core()) {
            return false;
        }
        self.surface.reblend(self.renderer, self.rt.core_mut())
    }
    fn acquire(&mut self) -> Acquire<wgpu::SurfaceTexture> {
        self.surface.acquire()
    }
    fn prepare(&mut self, drawable: wgpu::SurfaceTexture) -> PreparedPageFrame {
        let has_compositor = self.compositor.is_some();
        self.surface
            .prepare_draw(self.renderer, self.rt.core_mut(), has_compositor, drawable)
    }
    fn compositor_animating(&self) -> bool {
        self.compositor.as_ref().is_some_and(|c| c.animating())
            || self.rt.core().frame.compositor_redraw_requested()
    }

    fn render(&mut self, prepared: &mut PreparedPageFrame, dt: f64, update_ms: f64) -> bool {
        let render_target = self
            .surface
            .alpha
            .as_ref()
            .map_or(&prepared.target, |a| &a.view);
        let comp_animating = if let Some(comp) = self.compositor {
            self.rt.core_mut().frame.take_compositor_redraw();
            let mut f = Frame {
                device: &self.surface.gpu.device,
                queue: &self.surface.gpu.queue,
                encoder: &mut prepared.encoder,
                target: render_target,
                format: prepared.format,
                size: prepared.size,
                dt,
                update_ms,
                rt: self.rt,
                ui: self.renderer,
            };
            comp.render(&mut f);
            comp.animating() || f.rt.core().frame.compositor_redraw_requested()
        } else {
            let clear = self.rt.core().clear_color();
            host_step::draw_ui(
                self.renderer,
                &self.surface.gpu,
                &mut prepared.encoder,
                render_target,
                self.rt.core_mut(),
                prepared.size,
                clear,
            );
            false
        };
        self.capture(prepared);
        if let Some(alpha) = &self.surface.alpha {
            alpha.draw(&mut prepared.encoder, &prepared.target);
        }
        match (self.renderer.damage_drawn(), prepared.part.take()) {
            (Ok(crate::render::KeptDraw::Partial), part) => prepared.present_rect = part,
            _ => {}
        }
        comp_animating
    }

    fn submit_and_present(&mut self, prepared: PreparedPageFrame) -> Instant {
        self.surface
            .submit_and_present(self.renderer, prepared, self.captures)
    }

    fn clock_and_rt_mut(&mut self) -> (&mut FrameClock, &mut RuntimeCore) {
        (self.clock, self.rt.core_mut())
    }

    fn with_driver<R>(
        &mut self,
        f: impl FnOnce(&mut FrameClock, &mut RuntimeCore, &mut dyn AppDriver) -> R,
    ) -> R {
        let (rt, mut app) = self.rt.split_mut();
        f(self.clock, rt, &mut app)
    }

    fn step_before_acquire(&self) -> bool {
        true
    }

    fn on_frame_encoded(
        &mut self,
        at: Instant,
        started: Instant,
        update_ms: f64,
        presents_at: Option<Instant>,
    ) {
        self.frame_reports
            .drawn(Some(at), presents_at, started, update_ms);
    }

    fn preserve_shell_requests(&self) -> bool {
        true
    }
}

impl<S: 'static> PageDraw<'_, S> {
    fn capture(&mut self, prepared: &mut PreparedPageFrame) {
        let rt = self.rt.core_mut();
        #[cfg(any(debug_assertions, feature = "tooling"))]
        rt.capture_inspector_burst();
        let captures = rt.take_frame_captures();
        if captures.is_empty() {
            return;
        }
        let texture = self
            .surface
            .alpha
            .as_ref()
            .map_or(&prepared.frame.texture, |alpha| alpha.texture());
        prepared.capture = encode_gpu_captures(
            &self.surface.gpu.device,
            &mut prepared.encoder,
            texture,
            texture.usage().contains(wgpu::TextureUsages::COPY_SRC),
            prepared.format,
            prepared.size,
            rt.env.scale,
            captures,
            &mut |id, result| self.captures.send(id, result),
        );
    }
}
