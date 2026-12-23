//! Deterministic CPU-rasterized PNG golden assertions for [`super::TestApp`].

use std::path::{Path, PathBuf};

use crate::render::cpu_boot::{CpuPainter, Scene, Target};

use super::TestApp;

impl<S: 'static> TestApp<S> {
    /// Renders the current frame on the CPU via [`CpuPainter`] and encodes it as PNG bytes.
    ///
    /// Works deterministically on GPU-less hosts (including CI containers without Vulkan/Metal).
    /// Returns an error if the frame requires GPU-only effects that `CpuPainter` cannot rasterize.
    pub fn render_png_bytes(&mut self) -> Result<Vec<u8>, String> {
        let (width, height, rgba) = self.render_rgba()?;
        crate::drag_out::encode_png(width, height, &rgba)
            .ok_or_else(|| format!("failed to encode {width}x{height} RGBA buffer as PNG"))
    }

    /// Renders the current frame to tightly packed RGBA8 pixels `(width, height, bytes)`.
    pub fn render_rgba(&mut self) -> Result<(u32, u32, Vec<u8>), String> {
        let viewport = self.rt.window_viewport();
        let scale = self.rt.window_scale();
        let width = ((viewport.0 * scale).round() as u32).max(1);
        let height = ((viewport.1 * scale).round() as u32).max(1);

        let core = self.rt.core_mut();
        let mut painter = CpuPainter::new(1);
        let _ = painter.fill_masks(&mut core.text.atlas);
        let scene = Scene::new(
            &core.instances,
            &core.text.atlas,
            &core.images,
            (width, height),
            core.clear_color(),
        )
        .srgb_blend(core.srgb_blend())
        .fade_stops(core.fade_stops())
        .native_surfaces(!core.surfaces.is_empty())
        .font_smoothing(core.font_smoothing());

        let mut bgra = vec![0u8; width as usize * height as usize * 4];
        painter
            .paint(&scene, &mut Target::new(&mut bgra, width, height))
            .map_err(|why| format!("CpuPainter cannot render this frame: {why:?}"))?;

        let mut rgba = Vec::with_capacity(bgra.len());
        for px in bgra.as_chunks::<4>().0 {
            rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
        }
        Ok((width, height, rgba))
    }

    /// Compares the CPU-rendered current frame against a golden PNG at `path`.
    ///
    /// When `HOBEL_BLESS=1` is set in the environment, writes the rendered PNG to `path` (creating
    /// parent directories as needed) and returns immediately. Otherwise decodes `path` and asserts
    /// every RGBA channel matches within `max_channel_diff = 1`; on mismatch, writes a sibling
    /// `<stem>.actual.png` and panics with diagnostics.
    pub fn assert_golden_png(&mut self, path: impl AsRef<Path>) {
        self.assert_golden_png_with_tolerance(path, 1);
    }

    /// Like [`Self::assert_golden_png`], with a custom per-channel RGBA tolerance (`0..=255`).
    pub fn assert_golden_png_with_tolerance(
        &mut self,
        path: impl AsRef<Path>,
        max_channel_diff: u8,
    ) {
        let path = path.as_ref();
        let (width, height, actual) = self
            .render_rgba()
            .unwrap_or_else(|e| panic!("golden render failed for {}: {e}", path.display()));

        if crate::env::var("HOBEL_BLESS").as_deref() == Some("1") {
            crate::render::write_png(path, width, height, &actual)
                .unwrap_or_else(|e| panic!("failed to bless golden {}: {e}", path.display()));
            return;
        }

        let expected_bytes = std::fs::read(path).unwrap_or_else(|e| {
            panic!(
                "missing golden PNG {} ({e}); run with HOBEL_BLESS=1 to create it",
                path.display()
            )
        });
        let expected =
            image::load_from_memory_with_format(&expected_bytes, image::ImageFormat::Png)
                .unwrap_or_else(|e| panic!("failed to decode golden PNG {}: {e}", path.display()))
                .to_rgba8();

        let save_actual = || {
            let actual_path = actual_sibling_path(path);
            match crate::render::write_png(&actual_path, width, height, &actual) {
                Ok(()) => format!("wrote {}", actual_path.display()),
                Err(e) => format!("failed to write {}: {e}", actual_path.display()),
            }
        };
        if expected.width() != width || expected.height() != height {
            panic!(
                "golden PNG {} dimension mismatch: expected {}x{}, got {}x{} ({}; re-run with HOBEL_BLESS=1 to update)",
                path.display(),
                expected.width(),
                expected.height(),
                width,
                height,
                save_actual(),
            );
        }

        let exp_raw = expected.as_raw();
        let mut diff_pixels = 0usize;
        let mut max_diff = 0u8;
        for (a, b) in actual.as_chunks::<4>().0.iter().zip(exp_raw.as_chunks::<4>().0) {
            let px_max = (0..4).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0);
            if px_max > max_diff {
                max_diff = px_max;
            }
            if px_max > max_channel_diff {
                diff_pixels += 1;
            }
        }

        if diff_pixels > 0 {
            panic!(
                "golden PNG {} mismatch: {diff_pixels} pixel(s) exceeded tolerance {max_channel_diff} (max channel diff {max_diff}; {}; re-run with HOBEL_BLESS=1 to update)",
                path.display(),
                save_actual(),
            );
        }
    }
}

fn actual_sibling_path(path: &Path) -> PathBuf {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("golden");
    path.with_file_name(format!("{stem}.actual.png"))
}
