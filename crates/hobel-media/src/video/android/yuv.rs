//! Packs Android's flexible YUV_420_888 images into Hobel's CPU upload format.

use crate::native_surface::{ByteFrame, ColorInfo, Format, Orient};
use crate::video::nv12::byte_frame_to_rgba;

pub(super) struct Plane<'a> {
    pub(super) data: &'a [u8],
    pub(super) row: usize,
    pub(super) pixel: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Crop {
    pub(super) left: usize,
    pub(super) top: usize,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl Plane<'_> {
    fn grid(&self, x: usize, y: usize, width: usize, height: usize) -> Result<impl Iterator<Item = &[u8]>, String> {
        let span = (width - 1).checked_mul(self.pixel).and_then(|n| n.checked_add(1));
        let start = y.checked_mul(self.row).and_then(|n| n.checked_add(x.checked_mul(self.pixel)?));
        let geometry = span.zip(start).filter(|&(span, _)| self.pixel > 0 && span <= self.row.saturating_sub(x.saturating_mul(self.pixel)));
        let (span, start) = geometry.ok_or("Android YUV plane has invalid strides")?;
        let end = (height - 1).checked_mul(self.row).and_then(|n| n.checked_add(start)?.checked_add(span));
        let bytes = end.and_then(|end| self.data.get(start..end)).ok_or("Android YUV plane is truncated")?;
        Ok(bytes.chunks(self.row).map(move |row| &row[..span]))
    }
}

pub(super) fn pack(crop: Crop, [y, u, v]: [Plane<'_>; 3], format: Format, color: ColorInfo, orient: Orient) -> Result<ByteFrame, String> {
    let Crop { left, top, width, height } = crop;
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err("Android decoded video dimensions are out of range".into());
    }
    let (w, h) = (width as usize, height as usize);
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let luma = y.grid(left, top, w, h)?;
    let cb = u.grid(left / 2, top / 2, cw, ch)?;
    let cr = v.grid(left / 2, top / 2, cw, ch)?;
    let mut y_bytes = Vec::with_capacity(w * h);
    let mut uv_bytes = Vec::with_capacity(cw * ch * 2);
    for row in luma {
        if y.pixel == 1 { y_bytes.extend_from_slice(row); }
        else { y_bytes.extend(row.iter().step_by(y.pixel)); }
    }
    for (cb, cr) in cb.zip(cr) {
        for (&u, &v) in cb.iter().step_by(u.pixel).zip(cr.iter().step_by(v.pixel)) {
            uv_bytes.extend_from_slice(&[u, v]);
        }
    }
    let frame = ByteFrame { width, height, format, color, planes: [y_bytes, uv_bytes] };
    if orient == Orient::UP && width.is_multiple_of(2) && height.is_multiple_of(2) {
        return Ok(frame);
    }
    // NativeSurface's NV12 textures need even dimensions. Rotate atypical sources here too.
    let (width, height, mut bgra) = byte_frame_to_rgba(&frame, orient)?;
    for pixel in bgra.as_chunks_mut::<4>().0 { pixel.swap(0, 2); }
    Ok(ByteFrame { width, height, format: Format::Bgra, color: ColorInfo::default(), planes: [bgra, Vec::new()] })
}

#[cfg(test)]
#[path = "yuv_tests.rs"]
mod tests;
